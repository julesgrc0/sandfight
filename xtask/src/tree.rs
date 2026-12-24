use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::ErrorKind;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};

const SKIPPED_NAMES: [&str; 6] = [
    ".git",
    "node_modules",
    "target",
    ".gradle",
    ".kotlin",
    ".svelte-kit",
];

const SKIPPED_PATHS: [&str; 11] = [
    ".worktrees",
    ".superpowers",
    ".playwright-mcp",
    ".claude/worktrees",
    "dist",
    "web/build",
    "web/static/game",
    "web/.game-hidden",
    "mobile/android/build",
    "mobile/android/app/build",
    "mobile/android/app/src/main/jniLibs",
];

const SETTLING: Duration = Duration::from_millis(20);
const DEEPEST: usize = 32;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Entry {
    pub path: String,
    pub modified: u64,
    pub size: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tree {
    pub files: Vec<Entry>,
}

impl Tree {
    pub fn fingerprint(&self) -> u64 {
        self.part("")
    }

    pub fn part(&self, prefix: &str) -> u64 {
        let mut hasher = DefaultHasher::new();
        for file in self.under(prefix) {
            file.hash(&mut hasher);
        }
        hasher.finish()
    }

    pub fn under<'a>(&'a self, prefix: &'a str) -> impl Iterator<Item = &'a Entry> {
        self.files.iter().filter(move |file| {
            prefix.is_empty()
                || file
                    .path
                    .strip_prefix(prefix)
                    .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
        })
    }

    pub fn unstable(&self, now: SystemTime) -> bool {
        let now = nanoseconds(now);
        let settling = SETTLING.as_nanos() as u64;
        self.files
            .iter()
            .any(|file| now.abs_diff(file.modified) < settling)
    }
}

pub fn scan(root: &Path) -> Result<Tree> {
    let mut files = Vec::new();
    fs::read_dir(root).with_context(|| format!("lecture de {}", root.display()))?;
    walk(root, "", 0, &mut files);
    files.sort();
    Ok(Tree { files })
}

fn nanoseconds(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos() as u64)
}

fn walk(folder: &Path, relative: &str, depth: usize, files: &mut Vec<Entry>) {
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return,
        Err(_) => {
            files.push(Entry {
                path: format!("{relative}/?"),
                modified: nanoseconds(SystemTime::now()),
                size: 0,
            });
            return;
        }
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = if relative.is_empty() {
            name.clone()
        } else {
            format!("{relative}/{name}")
        };
        if SKIPPED_PATHS.contains(&path.as_str()) {
            continue;
        }
        let link = entry.file_type().is_ok_and(|kind| kind.is_symlink());
        let metadata = if link {
            fs::metadata(entry.path())
        } else {
            entry.metadata()
        };
        let Ok(metadata) = metadata else {
            continue;
        };
        if metadata.is_dir() {
            if !SKIPPED_NAMES.contains(&name.as_str()) && depth < DEEPEST {
                walk(&entry.path(), &path, depth + 1, files);
            }
            continue;
        }
        if skipped_file(&name, relative.is_empty()) {
            continue;
        }
        files.push(Entry {
            path,
            modified: metadata.modified().map_or(0, nanoseconds),
            size: metadata.len(),
        });
    }
}

fn skipped_file(name: &str, at_root: bool) -> bool {
    name == ".git"
        || name == ".DS_Store"
        || name.ends_with(".profraw")
        || at_root && name.starts_with("bench-") && name.ends_with(".json")
}

#[cfg(test)]
mod tests {
    use std::fs::File;
    use std::path::PathBuf;

    use super::*;

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Folder {
            let path = std::env::temp_dir().join(format!("xtask-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            Folder(path)
        }

        fn write(&self, path: &str, content: &str) {
            let path = self.0.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, content).unwrap();
        }

        fn date(&self, path: &str, seconds: u64) {
            File::options()
                .write(true)
                .open(self.0.join(path))
                .unwrap()
                .set_modified(UNIX_EPOCH + Duration::from_secs(seconds))
                .unwrap();
        }

        fn scan(&self) -> Tree {
            scan(&self.0).unwrap()
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn built_folders_and_local_files_are_left_out() {
        let folder = Folder::new("tree-exclusions");
        for path in [
            ".git/index",
            "target/debug/a",
            "web/node_modules/a",
            "web/.svelte-kit/a",
            "web/build/a",
            "web/static/game/a",
            "web/.game-hidden/a",
            "mobile/android/.gradle/a",
            "mobile/android/.kotlin/a",
            "mobile/android/build/a",
            "mobile/android/app/build/a",
            "mobile/android/app/src/main/jniLibs/a",
            ".worktrees/slot/a",
            ".superpowers/a",
            ".playwright-mcp/a",
            ".claude/worktrees/a",
            "dist/a",
            "crates/x/default.profraw",
            ".DS_Store",
            "bench-dev.json",
            "crates/x/.git",
            "crates/x/bench-kept.json",
            "crates/x/build/kept",
            ".claude/kept",
            "kept",
        ] {
            folder.write(path, "x");
        }
        let found: Vec<String> = folder.scan().files.into_iter().map(|f| f.path).collect();
        assert_eq!(
            found,
            [
                ".claude/kept",
                "crates/x/bench-kept.json",
                "crates/x/build/kept",
                "kept"
            ]
        );
    }

    #[test]
    fn the_fingerprint_follows_size_date_addition_and_removal() {
        let folder = Folder::new("tree-changes");
        folder.write("a/one", "1");
        folder.write("ab/two", "2");
        folder.date("a/one", 100);
        let first = folder.scan();
        folder.write("a/one", "11");
        folder.date("a/one", 100);
        let resized = folder.scan();
        assert_ne!(resized.fingerprint(), first.fingerprint());
        folder.date("a/one", 101);
        let dated = folder.scan();
        assert_ne!(dated.fingerprint(), resized.fingerprint());
        folder.write("a/three", "3");
        let added = folder.scan();
        assert_ne!(added.fingerprint(), dated.fingerprint());
        fs::remove_file(folder.0.join("a/three")).unwrap();
        assert_eq!(folder.scan().fingerprint(), dated.fingerprint());
        folder.write("ab/two", "22");
        assert_eq!(folder.scan().part("a"), dated.part("a"));
        assert_ne!(folder.scan().part("ab"), dated.part("ab"));
    }

    #[test]
    fn a_file_dated_just_now_makes_the_tree_unstable() {
        let folder = Folder::new("tree-unstable");
        folder.write("a", "1");
        folder.date("a", 100);
        let tree = folder.scan();
        let written = UNIX_EPOCH + Duration::from_secs(100);
        assert!(tree.unstable(written + Duration::from_millis(5)));
        assert!(!tree.unstable(written + Duration::from_millis(25)));
    }
}
