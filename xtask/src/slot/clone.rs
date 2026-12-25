use std::collections::VecDeque;
use std::ffi::OsStr;
use std::fs::{self, File, FileTimes, Metadata, TryLockError};
use std::io;
use std::num::NonZero;
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex};
use std::thread;
use std::time::SystemTime;

use anyhow::{Context, Result};

use super::{git, read};

pub const PARTIAL: &str = "target.partial";

const BUILD_LOCKS: [&str; 2] = [
    "target/debug/.cargo-build-lock",
    "target/outillage/.cargo-build-lock",
];
const PATH_BOUND: &str = "CMakeCache.txt";
const LINKED_ABOVE: u64 = 64 * 1024;
const LINKED_EXTENSIONS: [&str; 12] = [
    "rlib", "rmeta", "o", "so", "a", "bin", "wasm", "exe", "dll", "dylib", "lib", "pdb",
];
const SKIPPED: [&str; 5] = ["web-dist", "dist", "sheets", "tmp", "criterion"];
const SHARED_FOLDER: &str = "xtask";
const SHARED_FILES: [&str; 2] = ["proven.bin", "seconds.json"];

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct Cloned {
    pub linked: u64,
    pub copied: u64,
    pub bytes: u64,
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct Aligned {
    pub same: u64,
    pub different: u64,
}

#[derive(Default)]
struct Walk {
    waiting: VecDeque<PathBuf>,
    busy: usize,
    cloned: Cloned,
    folder_dates: Vec<(PathBuf, SystemTime)>,
    failure: Option<anyhow::Error>,
}

struct Visit {
    folders: Vec<PathBuf>,
    cloned: Cloned,
    date: (PathBuf, SystemTime),
}

pub fn hold_first_idle(checkouts: &[PathBuf]) -> Result<Option<(&Path, Vec<File>)>> {
    for checkout in checkouts {
        if let Some(locks) = try_hold(checkout)? {
            return Ok(Some((checkout, locks)));
        }
    }
    let Some(nearest) = checkouts.first() else {
        return Ok(None);
    };
    eprintln!(
        "attente de la fin de la compilation dans {}",
        nearest.display()
    );
    let locks = build_locks(nearest)?;
    for lock in &locks {
        lock.lock_shared()
            .map_err(|error| unlockable(nearest, error))?;
    }
    Ok(Some((nearest, locks)))
}

fn try_hold(checkout: &Path) -> Result<Option<Vec<File>>> {
    let locks = build_locks(checkout)?;
    for lock in &locks {
        match lock.try_lock_shared() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => return Ok(None),
            Err(TryLockError::Error(error)) => return Err(unlockable(checkout, error)),
        }
    }
    Ok(Some(locks))
}

fn build_locks(checkout: &Path) -> Result<Vec<File>> {
    let mut locks = Vec::new();
    for path in BUILD_LOCKS {
        match File::open(checkout.join(path)) {
            Ok(lock) => locks.push(lock),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(unlockable(checkout, error)),
        }
    }
    Ok(locks)
}

fn unlockable(checkout: &Path, error: io::Error) -> anyhow::Error {
    anyhow::Error::new(error).context(format!(
        "impossible de verrouiller la compilation de {}",
        checkout.display()
    ))
}

pub fn clone_target(source: &Path, destination: &Path) -> Result<Cloned> {
    let original = source.join("target");
    let target = destination.join("target");
    if target.exists() || !original.join("debug").is_dir() {
        return Ok(Cloned::default());
    }
    let partial = destination.join(PARTIAL);
    if partial.exists() {
        fs::remove_dir_all(&partial)
            .with_context(|| format!("impossible de supprimer {}", partial.display()))?;
    }
    let cloned = clone_tree(&original, &partial).and_then(|cloned| {
        fs::rename(&partial, &target)
            .with_context(|| format!("impossible de créer {}", target.display()))?;
        Ok(cloned)
    });
    if cloned.is_err() {
        let _ = fs::remove_dir_all(&partial);
    }
    cloned
}

pub fn align_dates(source: &Path, destination: &Path) -> Result<Aligned> {
    let tracked = read(git(destination).args(["ls-files", "-z"]))?;
    let mut aligned = Aligned::default();
    for name in tracked.split('\0').filter(|name| !name.is_empty()) {
        let copy = destination.join(name);
        match date_of_identical(&source.join(name), &copy) {
            Some(date) => {
                set_modified(&copy, date)
                    .with_context(|| format!("impossible de dater {}", copy.display()))?;
                aligned.same += 1;
            }
            None => aligned.different += 1,
        }
    }
    Ok(aligned)
}

fn date_of_identical(original: &Path, copy: &Path) -> Option<SystemTime> {
    let known = fs::symlink_metadata(original).ok()?;
    let fresh = fs::symlink_metadata(copy).ok()?;
    let comparable = known.is_file() && fresh.is_file() && known.len() == fresh.len();
    if !comparable || fs::read(original).ok()? != fs::read(copy).ok()? {
        return None;
    }
    known.modified().ok()
}

fn clone_tree(original: &Path, destination: &Path) -> Result<Cloned> {
    let walk = Mutex::new(Walk {
        waiting: VecDeque::from([PathBuf::new()]),
        ..Walk::default()
    });
    let changed = Condvar::new();
    let threads = thread::available_parallelism().map_or(1, NonZero::get);
    thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| work(original, destination, &walk, &changed));
        }
    });
    let walk = walk.into_inner().expect("aucun fil n'a paniqué");
    if let Some(failure) = walk.failure {
        return Err(failure);
    }
    for (folder, date) in walk.folder_dates {
        set_modified(&folder, date)
            .with_context(|| format!("impossible de dater {}", folder.display()))?;
    }
    Ok(walk.cloned)
}

fn work(original: &Path, destination: &Path, walk: &Mutex<Walk>, changed: &Condvar) {
    let mut state = walk.lock().expect("aucun fil n'a paniqué");
    loop {
        state = changed
            .wait_while(state, |walk| {
                walk.failure.is_none() && walk.waiting.is_empty() && walk.busy > 0
            })
            .expect("aucun fil n'a paniqué");
        if state.failure.is_some() {
            break;
        }
        let Some(folder) = state.waiting.pop_front() else {
            break;
        };
        state.busy += 1;
        drop(state);
        let visit = clone_folder(original, destination, &folder);
        state = walk.lock().expect("aucun fil n'a paniqué");
        state.busy -= 1;
        match visit {
            Ok(visit) => {
                state.waiting.extend(visit.folders);
                state.cloned.linked += visit.cloned.linked;
                state.cloned.copied += visit.cloned.copied;
                state.cloned.bytes += visit.cloned.bytes;
                state.folder_dates.push(visit.date);
            }
            Err(error) => state.failure = Some(error),
        }
        changed.notify_all();
    }
    changed.notify_all();
}

fn clone_folder(original: &Path, destination: &Path, folder: &Path) -> Result<Visit> {
    let from = original.join(folder);
    let to = destination.join(folder);
    let unreadable = || format!("impossible de lire {}", from.display());
    let date = fs::metadata(&from)
        .and_then(|metadata| metadata.modified())
        .with_context(unreadable)?;
    fs::create_dir(&to).with_context(|| format!("impossible de créer {}", to.display()))?;
    let mut visit = Visit {
        folders: Vec::new(),
        cloned: Cloned::default(),
        date: (to.clone(), date),
    };
    for entry in fs::read_dir(&from).with_context(unreadable)? {
        let entry = entry.with_context(unreadable)?;
        let name = entry.file_name();
        if !wanted(folder, &name) {
            continue;
        }
        let source = entry.path();
        let cloned = entry.metadata().and_then(|metadata| {
            if metadata.is_dir() {
                visit.folders.push(folder.join(&name));
            } else if metadata.is_symlink() {
                recreate_link(&source, &to.join(&name))?;
            } else if metadata.is_file() {
                clone_file(&source, &to.join(&name), &metadata, &mut visit.cloned)?;
            }
            Ok(())
        });
        if let Err(error) = cloned
            && source.symlink_metadata().is_ok()
        {
            return Err(error)
                .with_context(|| format!("impossible de copier {}", source.display()));
        }
    }
    Ok(visit)
}

fn wanted(folder: &Path, name: &OsStr) -> bool {
    if name == PATH_BOUND {
        false
    } else if folder.as_os_str().is_empty() {
        SKIPPED.iter().all(|skipped| name != *skipped)
    } else if folder == Path::new(SHARED_FOLDER) {
        SHARED_FILES.iter().any(|shared| name == *shared)
    } else {
        true
    }
}

fn clone_file(
    source: &Path,
    destination: &Path,
    metadata: &Metadata,
    cloned: &mut Cloned,
) -> io::Result<()> {
    if linkable(source, metadata) && fs::hard_link(source, destination).is_ok() {
        cloned.linked += 1;
    } else {
        fs::copy(source, destination)?;
        set_modified(destination, metadata.modified()?)?;
        cloned.copied += 1;
    }
    cloned.bytes += metadata.len();
    Ok(())
}

fn linkable(path: &Path, metadata: &Metadata) -> bool {
    metadata.len() > LINKED_ABOVE
        && match path.extension() {
            Some(extension) => LINKED_EXTENSIONS.iter().any(|linked| extension == *linked),
            None => executable(metadata),
        }
}

#[cfg(unix)]
fn executable(metadata: &Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt;
    metadata.permissions().mode() & 0o111 != 0
}

#[cfg(not(unix))]
fn executable(_: &Metadata) -> bool {
    false
}

#[cfg(unix)]
fn recreate_link(source: &Path, destination: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(fs::read_link(source)?, destination)
}

#[cfg(windows)]
fn recreate_link(source: &Path, destination: &Path) -> io::Result<()> {
    let pointed = fs::read_link(source)?;
    if source.is_dir() {
        std::os::windows::fs::symlink_dir(pointed, destination)
    } else {
        std::os::windows::fs::symlink_file(pointed, destination)
    }
}

pub fn set_modified(path: &Path, date: SystemTime) -> io::Result<()> {
    open_for_dating(path)?.set_times(FileTimes::new().set_modified(date))
}

#[cfg(not(windows))]
fn open_for_dating(path: &Path) -> io::Result<File> {
    File::open(path)
}

#[cfg(windows)]
fn open_for_dating(path: &Path) -> io::Result<File> {
    use std::os::windows::fs::OpenOptionsExt;
    const WRITE_ATTRIBUTES: u32 = 0x100;
    const BACKUP_SEMANTICS: u32 = 0x0200_0000;
    fs::OpenOptions::new()
        .access_mode(WRITE_ATTRIBUTES)
        .custom_flags(BACKUP_SEMANTICS)
        .open(path)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::slot::tests::{cleanup, sandbox};

    fn write(root: &Path, path: &str, size: usize) -> PathBuf {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, vec![b'x'; size]).unwrap();
        path
    }

    fn past(seconds: u64) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000 + seconds)
    }

    fn date(path: &Path) -> SystemTime {
        fs::metadata(path).unwrap().modified().unwrap()
    }

    fn pair(name: &str) -> (PathBuf, PathBuf, PathBuf) {
        let root = std::env::temp_dir().join(format!("sf-clone-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let (source, destination) = (root.join("source"), root.join("destination"));
        fs::create_dir_all(&source).unwrap();
        fs::create_dir_all(&destination).unwrap();
        (root, source, destination)
    }

    const BIG: usize = 70_000;

    #[cfg(unix)]
    #[test]
    fn only_big_artifacts_are_linked() {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};

        let (root, source, destination) = pair("links");
        let linked = ["debug/big.rlib", "debug/deps/big.o", "debug/program"];
        let copied = [
            "debug/small.rlib",
            "debug/big.d",
            "debug/big.json",
            "debug/plain",
        ];
        for path in linked {
            write(&source.join("target"), path, BIG);
        }
        write(&source.join("target"), "debug/small.rlib", 100);
        for path in &copied[1..] {
            write(&source.join("target"), path, BIG);
        }
        let program = source.join("target/debug/program");
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        std::os::unix::fs::symlink("big.rlib", source.join("target/debug/alias")).unwrap();
        let cloned = clone_target(&source, &destination).unwrap();
        let inode =
            |root: &Path, path: &str| fs::metadata(root.join("target").join(path)).unwrap().ino();
        for path in linked {
            assert_eq!(inode(&source, path), inode(&destination, path), "{path}");
        }
        for path in copied {
            assert_ne!(inode(&source, path), inode(&destination, path), "{path}");
        }
        assert_eq!((cloned.linked, cloned.copied), (3, 4));
        assert_eq!(cloned.bytes, 6 * BIG as u64 + 100);
        assert_eq!(
            fs::read_link(destination.join("target/debug/alias")).unwrap(),
            Path::new("big.rlib")
        );
        cleanup(&root);
    }

    #[test]
    fn outputs_of_other_tools_are_left_behind() {
        let (root, source, destination) = pair("skipped");
        let kept = [
            "debug/marker",
            "debug/tmp/kept",
            "xtask/proven.bin",
            "xtask/seconds.json",
            "debug/build/raylib/out/build/build.ninja",
        ];
        let left = [
            "debug/build/raylib/out/build/CMakeCache.txt",
            "xtask/verdicts.json",
            "xtask/runs/one",
            "web-dist/a",
            "dist/a",
            "sheets/a",
            "tmp/a",
            "criterion/a",
        ];
        for path in kept.iter().chain(&left) {
            write(&source.join("target"), path, 10);
        }
        clone_target(&source, &destination).unwrap();
        for path in kept {
            assert!(destination.join("target").join(path).is_file(), "{path}");
        }
        for path in left {
            assert!(!destination.join("target").join(path).exists(), "{path}");
        }
        assert!(!destination.join(PARTIAL).exists());
        cleanup(&root);
    }

    #[test]
    fn files_and_folders_keep_their_dates_and_copies_are_independent() {
        let (root, source, destination) = pair("dates");
        let target = source.join("target");
        let note = write(&target, "debug/deep/note.d", 10);
        set_modified(&note, past(1)).unwrap();
        set_modified(&target.join("debug/deep"), past(2)).unwrap();
        set_modified(&target.join("debug"), past(3)).unwrap();
        clone_target(&source, &destination).unwrap();
        let copy = destination.join("target/debug/deep/note.d");
        assert_eq!(date(&copy), past(1));
        assert_eq!(date(&destination.join("target/debug/deep")), past(2));
        assert_eq!(date(&destination.join("target/debug")), past(3));
        fs::write(&copy, "changed").unwrap();
        assert_eq!(fs::read(&note).unwrap(), vec![b'x'; 10]);
        cleanup(&root);
    }

    #[test]
    fn an_interrupted_copy_is_started_again() {
        let (root, source, destination) = pair("partial");
        write(&source, "target/debug/marker", 10);
        write(&destination, "target.partial/debug/leftover", 10);
        assert_eq!(clone_target(&source, &destination).unwrap().copied, 1);
        assert!(destination.join("target/debug/marker").is_file());
        assert!(!destination.join("target/debug/leftover").exists());
        assert!(!destination.join(PARTIAL).exists());
        cleanup(&root);
    }

    #[test]
    fn nothing_is_cloned_without_a_build_or_over_a_target() {
        let (root, source, destination) = pair("nothing");
        write(&source, "target/xtask/proven.bin", 8);
        assert_eq!(
            clone_target(&source, &destination).unwrap(),
            Cloned::default()
        );
        assert!(!destination.join("target").exists());
        write(&source, "target/debug/marker", 10);
        write(&destination, "target/own", 10);
        assert_eq!(
            clone_target(&source, &destination).unwrap(),
            Cloned::default()
        );
        assert!(!destination.join("target/debug").exists());
        cleanup(&root);
    }

    fn building(checkout: &Path) -> File {
        building_in(checkout, BUILD_LOCKS[0])
    }

    fn building_in(checkout: &Path, lock: &str) -> File {
        let path = write(checkout, lock, 0);
        let lock = File::open(path).unwrap();
        lock.lock().unwrap();
        lock
    }

    #[test]
    fn the_first_source_that_is_not_compiling_is_held() {
        let (root, first, second) = pair("idle");
        let sources = [first.clone(), second.clone()];
        let chosen = |sources: &[PathBuf]| {
            let (source, lock) = hold_first_idle(sources).unwrap().unwrap();
            (source.to_path_buf(), lock)
        };
        assert_eq!(chosen(&sources).0, first);
        let compilation = building(&first);
        assert_eq!(chosen(&sources).0, second);
        write(&second, BUILD_LOCKS[0], 0);
        let (source, held) = chosen(&sources);
        assert_eq!(source, second);
        let other = File::open(second.join(BUILD_LOCKS[0])).unwrap();
        assert!(other.try_lock().is_err());
        drop(held);
        other.try_lock().unwrap();
        drop(compilation);
        drop(other);
        let tooling = building_in(&first, BUILD_LOCKS[1]);
        assert_eq!(chosen(&sources).0, second);
        drop(tooling);
        assert_eq!(chosen(&sources).0, first);
        assert!(hold_first_idle(&[]).unwrap().is_none());
        cleanup(&root);
    }

    #[test]
    fn the_nearest_source_is_awaited_when_all_are_compiling() {
        let (root, first, second) = pair("awaited");
        let nearest = building(&first);
        let other = building(&second);
        let sources = [first.clone(), second];
        let (sender, receiver) = std::sync::mpsc::channel();
        thread::scope(|scope| {
            scope.spawn(|| {
                let (source, _lock) = hold_first_idle(&sources).unwrap().unwrap();
                sender.send(source.to_path_buf()).unwrap();
            });
            assert!(receiver.recv_timeout(Duration::from_millis(200)).is_err());
            drop(nearest);
            assert_eq!(receiver.recv().unwrap(), first);
        });
        drop(other);
        cleanup(&root);
    }

    #[test]
    fn only_identical_tracked_files_take_the_original_date() {
        let source = sandbox("align-source");
        let destination = sandbox("align-destination");
        for (name, original, copy) in [
            ("same", "one", Some("one")),
            ("changed", "one", Some("two")),
            ("absent", "", Some("three")),
        ] {
            if !original.is_empty() {
                fs::write(source.join(name), original).unwrap();
                set_modified(&source.join(name), past(1)).unwrap();
            }
            if let Some(copy) = copy {
                fs::write(destination.join(name), copy).unwrap();
                set_modified(&destination.join(name), past(9)).unwrap();
                read(git(&destination).args(["add", name])).unwrap();
            }
        }
        let aligned = align_dates(&source, &destination).unwrap();
        assert_eq!(
            aligned,
            Aligned {
                same: 2,
                different: 2
            }
        );
        assert_eq!(date(&destination.join("same")), past(1));
        assert_eq!(date(&destination.join("changed")), past(9));
        assert_eq!(date(&destination.join("absent")), past(9));
        cleanup(&source);
        cleanup(&destination);
    }
}
