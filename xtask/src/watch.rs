use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Child;
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use anyhow::{Context, Result, bail};

use crate::run::{bun, run_step, workspace_root};
use crate::suite::seconds_text;
use crate::{site, web};

const PAUSE: Duration = Duration::from_millis(250);

const ROOT_FILES: [&str; 3] = ["Cargo.toml", "Cargo.lock", ".cargo/config.toml"];

pub type Survey = BTreeMap<PathBuf, (SystemTime, u64)>;

pub trait Workshop {
    fn survey(&mut self) -> Survey;
    fn build(&mut self) -> Result<()>;
    fn running(&mut self) -> Result<bool>;
    fn report(&mut self, line: &str);
    fn rest(&mut self);
}

pub fn watch(shop: &mut impl Workshop) -> Result<()> {
    let mut built = shop.survey();
    let mut previous = built.clone();
    loop {
        shop.rest();
        if !shop.running()? {
            bail!("le serveur de développement s'est arrêté");
        }
        let current = shop.survey();
        if current != built && current == previous {
            let start = Instant::now();
            match shop.build() {
                Ok(()) => shop.report(&format!(
                    "web : reconstruit en {}",
                    seconds_text(start.elapsed().as_secs_f64())
                )),
                Err(error) => shop.report(&failure_line(&error)),
            }
            built = current.clone();
        }
        previous = current;
    }
}

fn failure_line(error: &anyhow::Error) -> String {
    format!("web : {error:#}")
}

fn record(path: PathBuf, found: &mut Survey) {
    let Ok(metadata) = fs::metadata(&path) else {
        return;
    };
    let Ok(modified) = metadata.modified() else {
        return;
    };
    if metadata.is_file() {
        found.insert(path, (modified, metadata.len()));
    }
}

fn walk(directory: &Path, found: &mut Survey) {
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if !kind.is_dir() {
            record(entry.path(), found);
            continue;
        }
        let name = entry.file_name();
        if name != "target" && !name.to_string_lossy().starts_with('.') {
            walk(&entry.path(), found);
        }
    }
}

pub fn survey(root: &Path) -> Survey {
    let mut found = Survey::new();
    walk(&root.join("crates"), &mut found);
    for name in ROOT_FILES {
        record(root.join(name), &mut found);
    }
    found
}

struct DevServer(Child);

impl Drop for DevServer {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

struct WebShop {
    root: PathBuf,
    site: PathBuf,
    first: Option<Survey>,
    server: DevServer,
}

fn rebuild(site: &Path) -> Result<()> {
    let dist = web::build(false)?;
    site::install_game(&dist, site)
}

impl Workshop for WebShop {
    fn survey(&mut self) -> Survey {
        self.first.take().unwrap_or_else(|| survey(&self.root))
    }

    fn build(&mut self) -> Result<()> {
        rebuild(&self.site)
    }

    fn running(&mut self) -> Result<bool> {
        if let Some(status) = self.server.0.try_wait()? {
            bail!("le serveur de développement s'est arrêté ({status})");
        }
        Ok(true)
    }

    fn report(&mut self, line: &str) {
        println!("{line}");
    }

    fn rest(&mut self) {
        thread::sleep(PAUSE);
    }
}

pub fn run() -> Result<()> {
    let root = workspace_root();
    let site = site::site_dir();
    site::ensure_site(&site)?;
    run_step(bun()?.arg("install"), "bun install")?;
    let first = survey(&root);
    web::find_emsdk()?;
    if let Err(error) = rebuild(&site) {
        println!("{}", failure_line(&error));
    }
    let server = bun()?
        .args(["run", "dev"])
        .spawn()
        .context("impossible de lancer : bun run dev")?;
    watch(&mut WebShop {
        root,
        site,
        first: Some(first),
        server: DevServer(server),
    })
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;

    use anyhow::anyhow;

    use super::*;

    struct Script {
        surveys: VecDeque<Survey>,
        outcomes: VecDeque<Result<()>>,
        builds: Vec<usize>,
        surveyed: usize,
        lines: Vec<String>,
    }

    impl Script {
        fn new(versions: &[u64], outcomes: Vec<Result<()>>) -> Self {
            Self {
                surveys: versions.iter().map(|&version| tree(version)).collect(),
                outcomes: outcomes.into(),
                builds: Vec::new(),
                surveyed: 0,
                lines: Vec::new(),
            }
        }
    }

    impl Workshop for Script {
        fn survey(&mut self) -> Survey {
            self.surveyed += 1;
            self.surveys.pop_front().expect("a survey is left")
        }

        fn build(&mut self) -> Result<()> {
            self.builds.push(self.surveyed);
            self.outcomes.pop_front().expect("a build is expected")
        }

        fn running(&mut self) -> Result<bool> {
            Ok(!self.surveys.is_empty())
        }

        fn report(&mut self, line: &str) {
            self.lines.push(line.to_string());
        }

        fn rest(&mut self) {}
    }

    fn tree(version: u64) -> Survey {
        Survey::from([(PathBuf::from("a.rs"), (SystemTime::UNIX_EPOCH, version))])
    }

    #[test]
    fn a_change_is_built_once_the_files_stop_moving() {
        let mut shop = Script::new(&[1, 2, 3, 3, 3], vec![Ok(())]);
        assert!(watch(&mut shop).is_err());
        assert_eq!(shop.builds, [4]);
        assert_eq!(shop.lines.len(), 1);
        assert!(shop.lines[0].starts_with("web : reconstruit en "));
    }

    #[test]
    fn a_failed_build_keeps_watching() {
        let mut shop = Script::new(&[1, 2, 2, 2, 3, 3], vec![Err(anyhow!("broken")), Ok(())]);
        assert!(watch(&mut shop).is_err());
        assert_eq!(shop.builds, [3, 6]);
        assert_eq!(shop.lines[0], "web : broken");
        assert!(shop.lines[1].starts_with("web : reconstruit en "));
    }

    #[test]
    fn an_unchanged_tree_builds_nothing() {
        let mut shop = Script::new(&[1, 1, 1, 1], Vec::new());
        assert!(watch(&mut shop).is_err());
        assert!(shop.builds.is_empty());
    }

    #[test]
    fn the_watch_ends_with_the_dev_server() {
        let mut shop = Script::new(&[1], Vec::new());
        let error = watch(&mut shop).unwrap_err();
        assert!(error.to_string().contains("serveur de développement"));
        assert_eq!(shop.surveyed, 1);
    }

    #[test]
    fn the_survey_skips_build_folders() {
        let root = std::env::temp_dir().join(format!("sf-watch-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        for file in [
            "crates/a/src/x.rs",
            "crates/a/target/y",
            "crates/a/.cache/z",
            "Cargo.toml",
            "README.md",
        ] {
            let path = root.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "1").unwrap();
        }
        let found: Vec<PathBuf> = survey(&root).into_keys().collect();
        assert_eq!(
            found,
            [root.join("Cargo.toml"), root.join("crates/a/src/x.rs")]
        );
        fs::remove_dir_all(&root).unwrap();
    }
}
