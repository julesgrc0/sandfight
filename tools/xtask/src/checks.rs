use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs;
use std::io::IsTerminal;
use std::num::NonZero;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::thread;
use std::time::{Instant, SystemTime};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::children::{self, Cancel, Stderr, Stopped};
use crate::run::{CLIPPY, SITE_STEPS, bun, cargo, format_args};
use crate::state::{Outcome, replace};
use crate::suite::{Store, behind_the_tests, hash_of, parallel, seconds_text};
use crate::tree::{self, Entry, Tree};

const SCHEMA: u32 = 1;
const MEMO: &str = "contents.json";
const MOST_SINGLE_FILES: usize = 24;
const FORMAT_SETTINGS: [&str; 3] = ["rust-toolchain.toml", "rustfmt.toml", ".rustfmt.toml"];
const RUST_FOLDERS: [&str; 2] = ["crates", "tools"];

#[derive(Default, Serialize, Deserialize)]
pub struct Contents {
    #[serde(flatten)]
    known: BTreeMap<String, (u64, u64, u64)>,
}

impl Contents {
    pub fn load(folder: &Path) -> Contents {
        fs::read(folder.join(MEMO))
            .ok()
            .and_then(|text| serde_json::from_slice(&text).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, folder: &Path) -> Result<()> {
        fs::create_dir_all(folder).with_context(|| format!("création de {}", folder.display()))?;
        replace(&folder.join(MEMO), &serde_json::to_vec(self)?)
    }

    fn digest(&mut self, root: &Path, file: &Entry) -> Result<u64> {
        if let Some(&(modified, size, digest)) = self.known.get(&file.path)
            && (modified, size) == (file.modified, file.size)
        {
            return Ok(digest);
        }
        let digest = hash_of(read(root, &file.path)?);
        self.known
            .insert(file.path.clone(), (file.modified, file.size, digest));
        Ok(digest)
    }

    fn digests<'a>(
        &mut self,
        root: &Path,
        files: impl Iterator<Item = &'a Entry>,
    ) -> Result<Vec<(&'a str, u64)>> {
        files
            .map(|file| Ok((file.path.as_str(), self.digest(root, file)?)))
            .collect()
    }
}

pub struct Checks<'a> {
    pub root: &'a Path,
    pub tree: &'a Tree,
    pub setting: u64,
    pub cached: bool,
    pub contents: &'a Mutex<Contents>,
}

pub struct Keyed {
    path: String,
    key: u64,
}

fn read(root: &Path, path: &str) -> Result<Vec<u8>> {
    fs::read(root.join(path)).with_context(|| format!("lecture de {path}"))
}

fn outcome(green: bool, report: String) -> Outcome {
    Outcome {
        green,
        report,
        seconds: 0.0,
        unsaved: false,
    }
}

fn passed(label: &str, start: Instant) -> Outcome {
    let elapsed = seconds_text(start.elapsed().as_secs_f64());
    outcome(true, format!("==> {label} : ok en {elapsed}"))
}

fn known(label: &str) -> Outcome {
    outcome(true, format!("==> {label} : déjà vérifié"))
}

pub fn capture(command: &mut Command, label: &str, cancel: &Cancel) -> Result<Outcome, Stopped> {
    let start = Instant::now();
    let output = children::output(command, cancel, Stderr::Captured)?;
    if output.status.success() {
        return Ok(passed(label, start));
    }
    Ok(outcome(
        false,
        format!(
            "échec : {label} ({})\n{}{}",
            output.status,
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ),
    ))
}

impl Checks<'_> {
    fn store(&self) -> Store {
        Store::open(self.root)
    }

    fn proven(&self, store: &Store, key: u64) -> bool {
        self.cached && store.is_proven(key)
    }

    fn digests<'e>(&self, files: impl Iterator<Item = &'e Entry>) -> Result<Vec<(&'e str, u64)>> {
        self.contents
            .lock()
            .expect("aucun fil n'a paniqué")
            .digests(self.root, files)
    }

    fn format_settings(&self) -> Vec<Option<Vec<u8>>> {
        FORMAT_SETTINGS
            .iter()
            .map(|file| fs::read(self.root.join(file)).ok())
            .collect()
    }

    fn format_key(&self, settings: &[Option<Vec<u8>>], content: u64) -> u64 {
        hash_of((SCHEMA, "format", self.setting, settings, content))
    }

    fn format_keys(&self) -> Result<Vec<Keyed>> {
        let settings = self.format_settings();
        let sources = RUST_FOLDERS
            .iter()
            .flat_map(|folder| self.tree.under(folder))
            .filter(|file| file.path.ends_with(".rs"));
        Ok(self
            .digests(sources)?
            .into_iter()
            .map(|(path, content)| Keyed {
                path: path.to_string(),
                key: self.format_key(&settings, content),
            })
            .collect())
    }

    pub fn format(&self, cancel: &Cancel) -> Result<Outcome, Stopped> {
        let start = Instant::now();
        let mut store = self.store();
        let keys = self.format_keys()?;
        let unproven: Vec<&Keyed> = keys
            .iter()
            .filter(|file| !self.proven(&store, file.key))
            .collect();
        if unproven.is_empty() {
            return Ok(known("format"));
        }
        if !self.cached || unproven.len() > MOST_SINGLE_FILES {
            let terminal = std::io::stdout().is_terminal();
            let mut found = capture(cargo().args(format_args(terminal)), "format", cancel)?;
            if found.green {
                let all: Vec<u64> = keys.iter().map(|file| file.key).collect();
                if self.unchanged(
                    |now| Ok(now.format_keys()?.iter().map(|f| f.key).collect()),
                    &all,
                )? {
                    store.prove(&all)?;
                } else {
                    found.unsaved = true;
                }
            }
            return Ok(found);
        }
        let settings = self.format_settings();
        let threads = thread::available_parallelism().map_or(1, NonZero::get);
        let checked = parallel(&unproven, threads, |file| {
            let content = read(self.root, &file.path)?;
            let difference = format_file(self.root, &file.path, &content, cancel)?;
            Ok::<_, Stopped>((hash_of(content), difference))
        });
        let mut green = Vec::new();
        let mut differences = String::new();
        for checked in checked {
            match checked? {
                (content, None) => green.push(self.format_key(&settings, content)),
                (_, Some(difference)) => differences.push_str(&difference),
            }
        }
        store.prove(&green)?;
        if differences.is_empty() {
            return Ok(passed("format", start));
        }
        Ok(outcome(false, format!("échec : format\n{differences}")))
    }

    fn unchanged<T: PartialEq>(
        &self,
        compute: impl FnOnce(&Checks) -> Result<T>,
        before: &T,
    ) -> Result<bool> {
        let tree = tree::scan(self.root)?;
        let now = Checks {
            tree: &tree,
            ..*self
        };
        Ok(compute(&now)? == *before)
    }

    fn clippy_key(&self) -> Result<u64> {
        let files = self
            .tree
            .files
            .iter()
            .filter(|file| !file.path.starts_with("web/"));
        Ok(hash_of((
            SCHEMA,
            "clippy",
            self.setting,
            self.digests(files)?,
        )))
    }

    fn site_key(&self) -> Result<u64> {
        let manifests = self.tree.under("crates").filter(|file| {
            file.path.matches('/').count() == 2 && file.path.ends_with("/Cargo.toml")
        });
        let files = self
            .tree
            .under("web")
            .chain(manifests)
            .chain(self.tree.under("tools/xtask/Cargo.toml"));
        let digests = self.digests(files)?;
        let bun = executable_stamp("bun", std::env::var_os("PATH").as_deref());
        Ok(hash_of((SCHEMA, "site", self.setting, bun, digests)))
    }

    pub fn clippy(&self, cancel: &Cancel) -> Result<Outcome, Stopped> {
        self.once(
            "clippy",
            |now| now.clippy_key(),
            || {
                let mut command = cargo();
                command.args(CLIPPY);
                capture(&mut behind_the_tests(command), "clippy", cancel)
            },
        )
    }

    pub fn site(&self, cancel: &Cancel) -> Result<Outcome, Stopped> {
        self.once(
            "site",
            |now| now.site_key(),
            || {
                let mut reports = Vec::new();
                for (label, args) in SITE_STEPS {
                    let found = {
                        let mut command = bun()?;
                        command.args(args);
                        capture(&mut behind_the_tests(command), label, cancel)?
                    };
                    if !found.green {
                        return Ok(found);
                    }
                    reports.push(found.report);
                }
                Ok(outcome(true, reports.join("\n")))
            },
        )
    }

    fn once(
        &self,
        label: &str,
        key_of: impl Fn(&Checks) -> Result<u64>,
        check: impl FnOnce() -> Result<Outcome, Stopped>,
    ) -> Result<Outcome, Stopped> {
        let mut store = self.store();
        let key = key_of(self)?;
        if self.proven(&store, key) {
            return Ok(known(label));
        }
        let mut found = check()?;
        if found.green {
            if self.unchanged(&key_of, &key)? {
                store.prove(&[key])?;
            } else {
                found.unsaved = true;
            }
        }
        Ok(found)
    }
}

fn executable_stamp(
    name: &str,
    search: Option<&OsStr>,
) -> Option<(PathBuf, Option<SystemTime>, u64)> {
    let file = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    let found = std::env::split_paths(search?)
        .map(|folder| folder.join(&file))
        .find(|path| path.is_file())?;
    let resolved = fs::canonicalize(found).ok()?;
    let metadata = fs::metadata(&resolved).ok()?;
    Some((resolved, metadata.modified().ok(), metadata.len()))
}

fn format_file(
    root: &Path,
    path: &str,
    content: &[u8],
    cancel: &Cancel,
) -> Result<Option<String>, Stopped> {
    let mut command = Command::new("rustfmt");
    command
        .current_dir(root)
        .args(["--check", "--edition", "2024", "--color", "never"]);
    let output =
        children::output_with_input(&mut command, Some(content), cancel, Stderr::Captured)?;
    if output.status.success() && output.stdout.is_empty() {
        return Ok(None);
    }
    let shown = PathBuf::from(path);
    Ok(Some(format!(
        "{} :\n{}{}",
        shown.display(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pipeline::fake::Folder;
    use crate::tree;

    const TIDY: &str = "fn main() {}\n";

    fn with<T>(folder: &Folder, act: impl FnOnce(&Checks) -> T) -> T {
        let tree = tree::scan(&folder.0).unwrap();
        act(&Checks {
            root: &folder.0,
            tree: &tree,
            setting: 7,
            cached: true,
            contents: &Mutex::default(),
        })
    }

    fn project(name: &str) -> Folder {
        let folder = Folder::new(name);
        folder.write("crates/a.rs", TIDY);
        folder.write("tools/xtask/main.rs", "mod absent;\n\nfn main() {}\n");
        folder.write("web/src/app.css", "a");
        folder.write("crates/x/Cargo.toml", "");
        folder
    }

    #[test]
    fn a_badly_formatted_file_is_named_and_a_good_one_is_proven() {
        let folder = project("checks-format");
        let green = with(&folder, |checks| checks.format(&Cancel::never())).unwrap();
        assert!(green.green, "{}", green.report);
        let again = with(&folder, |checks| checks.format(&Cancel::never())).unwrap();
        assert_eq!(again.report, "==> format : déjà vérifié");
        folder.write("crates/a.rs", "fn  main() {}\n");
        let red = with(&folder, |checks| checks.format(&Cancel::never())).unwrap();
        assert!(!red.green);
        assert!(red.report.contains("crates/a.rs :"), "{}", red.report);
        assert!(
            !red.report.contains("tools/xtask/main.rs"),
            "{}",
            red.report
        );
    }

    #[test]
    fn keys_follow_the_contents_they_cover() {
        let folder = project("checks-keys");
        let keys = |folder: &Folder| {
            with(folder, |checks| {
                (checks.clippy_key().unwrap(), checks.site_key().unwrap())
            })
        };
        let first = keys(&folder);
        folder.write("crates/a.rs", "fn main() { }\n");
        let source = keys(&folder);
        assert_ne!(source.0, first.0);
        assert_eq!(source.1, first.1);
        folder.write("web/src/app.css", "b");
        let style = keys(&folder);
        assert_eq!(style.0, source.0);
        assert_ne!(style.1, source.1);
        folder.write("crates/x/Cargo.toml", "[dependencies]");
        let manifest = keys(&folder);
        assert_ne!(manifest.0, style.0);
        assert_ne!(manifest.1, style.1);
    }

    #[test]
    fn a_check_proves_nothing_when_the_files_change_under_it() {
        let folder = project("checks-moving");
        let found = with(&folder, |checks| {
            checks.once(
                "site",
                |now| now.site_key(),
                || {
                    folder.write("web/src/app.css", "autre");
                    Ok(outcome(true, String::new()))
                },
            )
        })
        .unwrap();
        assert!(found.green && found.unsaved);
        let again = with(&folder, |checks| checks.site_key()).unwrap();
        assert!(!Store::open(&folder.0).is_proven(again));
    }

    #[test]
    fn a_failed_command_keeps_its_output() {
        let failure = capture(cargo().arg("no-such-command"), "faux", &Cancel::never()).unwrap();
        assert!(!failure.green);
        assert!(failure.report.contains("échec : faux"));
        assert!(failure.report.contains("no-such-command"));
    }

    #[test]
    fn clippy_follows_every_file_outside_the_site() {
        let folder = project("checks-clippy");
        let key = |folder: &Folder| with(folder, |checks| checks.clippy_key().unwrap());
        let first = key(&folder);
        folder.write("web/src/app.css", "b");
        assert_eq!(key(&folder), first);
        folder.write("mobile/ios/Info.plist", "a");
        assert_ne!(key(&folder), first);
    }

    #[test]
    fn another_executable_on_the_path_changes_its_stamp() {
        let folder = Folder::new("checks-stamp");
        let name = format!("tool{}", std::env::consts::EXE_SUFFIX);
        folder.write(&format!("one/{name}"), "1");
        folder.write(&format!("two/{name}"), "22");
        let stamp = |order: &[&str]| {
            let folders = order.iter().map(|part| folder.0.join(part));
            executable_stamp("tool", Some(&std::env::join_paths(folders).unwrap()))
        };
        assert_ne!(stamp(&["one", "two"]), stamp(&["two", "one"]));
        assert_eq!(stamp(&["absent"]), None);
    }

    #[test]
    fn a_proven_site_is_not_checked_again() {
        let folder = project("checks-site");
        let key = with(&folder, |checks| checks.site_key()).unwrap();
        Store::open(&folder.0).prove(&[key]).unwrap();
        let found = with(&folder, |checks| checks.site(&Cancel::never())).unwrap();
        assert_eq!(found.report, "==> site : déjà vérifié");
    }
}
