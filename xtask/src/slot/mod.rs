mod clone;

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

use anyhow::{Context, Result, bail};

use crate::cli::SlotCommand;
use crate::run::{TEST_BUILD, cargo, run_step, workspace_root};

use clone::{Cloned, PARTIAL, align_dates, clone_target, hold_first_idle};

pub const SLOT_COUNT: usize = 4;

const KEPT_PER_CRATE: usize = 3;
const SHARED_CRATE_NAME: &str = "suite";
const KEPT_FOR_SHARED_NAME: usize = 15;
const SWEPT_AFTER: Duration = Duration::from_secs(6 * 60 * 60);

const CALLER_REPOSITORY: [&str; 6] = [
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_OBJECT_DIRECTORY",
    "GIT_COMMON_DIR",
    "GIT_PREFIX",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slot {
    pub name: String,
    pub path: PathBuf,
    pub head: String,
    pub branch: Option<String>,
    pub state: State,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum State {
    Free,
    Taken,
    Dirty,
}

pub fn run(command: SlotCommand) -> Result<()> {
    let root = workspace_root();
    match command {
        SlotCommand::Open { branch, base } => {
            println!("{}", open(&root, &branch, &base)?.display());
        }
        SlotCommand::Close { branch } => {
            println!("emplacement libéré : {}", close(&root, &branch)?.display());
        }
        SlotCommand::List => {
            for slot in slots(&primary_checkout(&root)?)? {
                println!("{}", line(&slot));
            }
        }
        SlotCommand::Refresh => {
            read(git(&root).args(["fetch", "origin", "main"]))?;
            let count = refresh(&root, "origin/main", &mut |path| {
                run_step(
                    cargo()
                        .current_dir(path)
                        .args(["build", "--package", "xtask"]),
                    &format!("compilation de xtask dans {}", path.display()),
                )?;
                run_step(
                    cargo().current_dir(path).args(TEST_BUILD),
                    &format!("compilation des tests dans {}", path.display()),
                )
            })?;
            println!("emplacements à jour : {count}");
        }
    }
    Ok(())
}

pub fn primary_checkout(from: &Path) -> Result<PathBuf> {
    let common = read(git(from).args(["rev-parse", "--path-format=absolute", "--git-common-dir"]))?;
    Path::new(&common)
        .parent()
        .map(Path::to_path_buf)
        .with_context(|| format!("dépôt principal introuvable depuis {}", from.display()))
}

fn lock_slots(primary: &Path) -> Result<File> {
    let directory = primary.join(".worktrees");
    fs::create_dir_all(&directory)
        .with_context(|| format!("impossible de créer {}", directory.display()))?;
    let path = directory.join("slots.lock");
    let file =
        File::create(&path).with_context(|| format!("impossible de créer {}", path.display()))?;
    file.lock()
        .with_context(|| format!("impossible de verrouiller {}", path.display()))?;
    Ok(file)
}

pub fn slots(primary: &Path) -> Result<Vec<Slot>> {
    let mut found = Vec::new();
    for number in 1..=SLOT_COUNT {
        let path = slot_path(primary, number);
        if !path.join(".git").is_file() {
            continue;
        }
        let head = read(git(&path).args(["rev-parse", "HEAD"]))?;
        let full_name = read(git(&path).args(["rev-parse", "--symbolic-full-name", "HEAD"]))?;
        let branch = full_name.strip_prefix("refs/heads/").map(String::from);
        let state = state(&path, &head, branch.as_deref())?;
        found.push(Slot {
            name: slot_name(number),
            path,
            head,
            branch,
            state,
        });
    }
    Ok(found)
}

pub fn open(from: &Path, branch: &str, base: &str) -> Result<PathBuf> {
    let primary = primary_checkout(from)?;
    let checked = read(git(&primary).args(["check-ref-format", "--branch", branch]));
    if checked.ok().as_deref() != Some(branch) {
        bail!("nom de branche invalide : {branch}");
    }
    let _guard = lock_slots(&primary)?;
    read(git(&primary).args(["worktree", "prune"]))?;
    let all = slots(&primary)?;
    if let Some(path) = checkout_of(&primary, branch)? {
        if all.iter().any(|slot| same_directory(&slot.path, &path)) {
            tidy(&path);
        }
        return Ok(path);
    }
    let local = has_reference(&primary, &format!("refs/heads/{branch}"))?;
    let remote = format!("refs/remotes/origin/{branch}");
    let existing = local || has_reference(&primary, &remote)?;
    let target = if local {
        resolve(&primary, &format!("refs/heads/{branch}"))?
    } else if existing {
        resolve(&primary, &remote)?
    } else {
        resolve(from, base)?
    };
    let (path, created) = match nearest_free(&primary, &all, &target)? {
        Some(path) => (path, false),
        None => (create_slot(&primary, &all, &target)?, true),
    };
    let mut switch = git(&path);
    switch.arg("switch");
    if existing {
        switch.arg(branch);
    } else {
        switch.args(["-c", branch, &target]);
    }
    read(&mut switch)?;
    if created {
        seed(&primary, &all, &path);
    }
    tidy(&path);
    Ok(path)
}

pub fn close(from: &Path, branch: &str) -> Result<PathBuf> {
    let primary = primary_checkout(from)?;
    let _guard = lock_slots(&primary)?;
    let Some(slot) = slots(&primary)?
        .into_iter()
        .find(|slot| slot.branch.as_deref() == Some(branch))
    else {
        bail!("aucun emplacement sur la branche {branch}");
    };
    if slot.state == State::Dirty {
        bail!("modifications non committées dans {}", slot.path.display());
    }
    read(git(&slot.path).args(["switch", "--detach"]))?;
    Ok(slot.path)
}

pub fn refresh(
    from: &Path,
    base: &str,
    warm: &mut dyn FnMut(&Path) -> Result<()>,
) -> Result<usize> {
    let primary = primary_checkout(from)?;
    let mut count = 0;
    let mut failed = Vec::new();
    for number in 1..=SLOT_COUNT {
        let Some(path) = move_free_slot(&primary, number, base)? else {
            continue;
        };
        if let Err(error) = warm(&path) {
            eprintln!("{error:#}");
            failed.push(slot_name(number));
            continue;
        }
        count += 1;
    }
    if !failed.is_empty() {
        bail!("échec de la préparation de {}", failed.join(", "));
    }
    Ok(count)
}

fn move_free_slot(primary: &Path, number: usize, base: &str) -> Result<Option<PathBuf>> {
    let _guard = lock_slots(primary)?;
    let name = slot_name(number);
    let Some(slot) = slots(primary)?
        .into_iter()
        .find(|slot| slot.name == name && slot.state == State::Free)
    else {
        return Ok(None);
    };
    read(git(&slot.path).args(["switch", "--detach", base]))?;
    seed(primary, &slots(primary)?, &slot.path);
    tidy(&slot.path);
    Ok(Some(slot.path))
}

pub fn sweep(target: &Path, now: SystemTime) -> Result<u64> {
    let mut folders = vec![
        target.join("debug/incremental"),
        target.join("outillage/incremental"),
    ];
    for entry in listed(target)? {
        folders.push(entry.path().join("debug/incremental"));
    }
    let mut freed = 0;
    for folder in folders {
        freed += sweep_incremental(&folder, now)?;
    }
    Ok(freed)
}

fn listed(folder: &Path) -> Result<Vec<fs::DirEntry>> {
    let unreadable = || format!("impossible de lire {}", folder.display());
    match fs::read_dir(folder) {
        Ok(entries) => entries.collect::<io::Result<_>>().with_context(unreadable),
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
            ) =>
        {
            Ok(Vec::new())
        }
        Err(error) => Err(error).with_context(unreadable),
    }
}

fn sweep_incremental(folder: &Path, now: SystemTime) -> Result<u64> {
    let mut crates: BTreeMap<String, Vec<(SystemTime, PathBuf)>> = BTreeMap::new();
    for entry in listed(folder)? {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some((crate_name, _)) = name.rsplit_once('-') else {
            continue;
        };
        if let Ok(date) = entry.metadata().and_then(|metadata| metadata.modified()) {
            let builds = crates.entry(crate_name.to_string()).or_default();
            builds.push((date, entry.path()));
        }
    }
    let mut freed = 0;
    for (crate_name, mut builds) in crates {
        let kept = if crate_name == SHARED_CRATE_NAME {
            KEPT_FOR_SHARED_NAME
        } else {
            KEPT_PER_CRATE
        };
        builds.sort_by(|left, right| right.cmp(left));
        for (date, path) in builds.into_iter().skip(kept) {
            let old = now.duration_since(date).is_ok_and(|age| age > SWEPT_AFTER);
            if old {
                let size = folder_size(&path);
                if fs::remove_dir_all(&path).is_ok() {
                    freed += size;
                }
            }
        }
    }
    Ok(freed)
}

fn folder_size(folder: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(folder) else {
        return 0;
    };
    entries
        .flatten()
        .map(|entry| match entry.metadata() {
            Ok(metadata) if metadata.is_dir() => folder_size(&entry.path()),
            Ok(metadata) => metadata.len(),
            Err(_) => 0,
        })
        .sum()
}

fn tidy(slot: &Path) {
    if let Err(error) = sweep(&slot.join("target"), SystemTime::now()) {
        eprintln!("nettoyage impossible : {error:#}");
    }
}

pub fn git(directory: &Path) -> Command {
    let mut command = Command::new("git");
    command.current_dir(directory);
    for name in CALLER_REPOSITORY {
        command.env_remove(name);
    }
    command
}

pub fn read(command: &mut Command) -> Result<String> {
    let words: Vec<_> = command
        .get_args()
        .map(|word| word.to_string_lossy())
        .collect();
    let label = format!("git {}", words.join(" "));
    let output = command
        .output()
        .with_context(|| format!("impossible de lancer : {label}"))?;
    if !output.status.success() {
        bail!(
            "échec : {label} ({})\n{}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim_end()
        );
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .trim_end()
        .to_string())
}

fn slot_name(number: usize) -> String {
    format!("slot-{number}")
}

fn slot_path(primary: &Path, number: usize) -> PathBuf {
    primary.join(".worktrees").join(slot_name(number))
}

fn state(path: &Path, head: &str, branch: Option<&str>) -> Result<State> {
    let interrupted = format!(":(exclude){PARTIAL}");
    let changes = ["status", "--porcelain", "--", ".", &interrupted];
    if !read(git(path).args(changes))?.is_empty() {
        return Ok(State::Dirty);
    }
    if branch.is_some() {
        return Ok(State::Taken);
    }
    let holders = read(git(path).args([
        "for-each-ref",
        "--contains",
        head,
        "--count=1",
        "refs/heads",
        "refs/remotes",
    ]))?;
    Ok(if holders.is_empty() {
        State::Taken
    } else {
        State::Free
    })
}

fn line(slot: &Slot) -> String {
    let short = &slot.head[..slot.head.len().min(7)];
    let content = match (slot.state, &slot.branch) {
        (State::Free, _) => "libre".to_string(),
        (State::Taken, Some(branch)) => branch.clone(),
        (State::Taken, None) => format!("commit sans branche {short}"),
        (State::Dirty, Some(branch)) => format!("{branch} (modifié)"),
        (State::Dirty, None) => format!("commit détaché {short} (modifié)"),
    };
    format!("{}  {content}", slot.name)
}

fn checkout_of(primary: &Path, branch: &str) -> Result<Option<PathBuf>> {
    let listing = read(git(primary).args(["worktree", "list", "--porcelain"]))?;
    let wanted = format!("branch refs/heads/{branch}");
    Ok(listing
        .split("\n\n")
        .filter(|block| !block.lines().any(|line| line.starts_with("prunable")))
        .find(|block| block.lines().any(|line| line == wanted))
        .and_then(|block| {
            block
                .lines()
                .find_map(|line| line.strip_prefix("worktree "))
        })
        .map(PathBuf::from))
}

fn same_directory(left: &Path, right: &Path) -> bool {
    matches!(
        (fs::canonicalize(left), fs::canonicalize(right)),
        (Ok(left), Ok(right)) if left == right
    )
}

fn has_reference(primary: &Path, reference: &str) -> Result<bool> {
    let found = read(git(primary).args(["for-each-ref", "--format=%(refname)", reference]))?;
    Ok(found.lines().any(|line| line == reference))
}

fn resolve(directory: &Path, revision: &str) -> Result<String> {
    read(git(directory).args(["rev-parse", "--verify", &format!("{revision}^{{commit}}")]))
}

fn distance(primary: &Path, head: &str, target: &str) -> Result<u64> {
    let range = format!("{head}...{target}");
    read(git(primary).args(["rev-list", "--count", &range]))?
        .parse()
        .with_context(|| format!("distance illisible depuis {head}"))
}

fn donors(primary: &Path, all: &[Slot], slot: &Path, target: &str) -> Result<Vec<PathBuf>> {
    let checkouts = std::iter::once(primary).chain(all.iter().map(|other| other.path.as_path()));
    let mut found = Vec::new();
    for checkout in checkouts {
        if same_directory(checkout, slot) || !checkout.join("target/debug").is_dir() {
            continue;
        }
        let distance = distance(primary, &resolve(checkout, "HEAD")?, target)?;
        found.push((distance, checkout.to_path_buf()));
    }
    found.sort_by_key(|&(distance, _)| distance);
    Ok(found.into_iter().map(|(_, checkout)| checkout).collect())
}

fn seed(primary: &Path, all: &[Slot], slot: &Path) {
    if let Err(error) = clone_nearest_target(primary, all, slot) {
        eprintln!("emplacement sans target copié : {error:#}");
    }
}

fn clone_nearest_target(primary: &Path, all: &[Slot], slot: &Path) -> Result<()> {
    if slot.join("target").exists() {
        return Ok(());
    }
    let sources = donors(primary, all, slot, &resolve(slot, "HEAD")?)?;
    let Some((source, _build_lock)) = hold_first_idle(&sources)? else {
        return Ok(());
    };
    let cloned = clone_target(source, slot)?;
    if cloned == Cloned::default() {
        return Ok(());
    }
    let aligned = align_dates(source, slot)?;
    eprintln!(
        "target copié depuis {} : {} liens, {} copies, {} Mo ; {} sources inchangées, {} à recompiler",
        source.display(),
        cloned.linked,
        cloned.copied,
        cloned.bytes / 1_000_000,
        aligned.same,
        aligned.different
    );
    Ok(())
}

fn nearest_free(primary: &Path, all: &[Slot], target: &str) -> Result<Option<PathBuf>> {
    let mut nearest: Option<(u64, &Slot)> = None;
    for slot in all.iter().filter(|slot| slot.state == State::Free) {
        let distance = distance(primary, &slot.head, target)?;
        if nearest.is_none_or(|(best, _)| distance < best) {
            nearest = Some((distance, slot));
        }
    }
    Ok(nearest.map(|(_, slot)| slot.path.clone()))
}

fn create_slot(primary: &Path, all: &[Slot], target: &str) -> Result<PathBuf> {
    let missing = (1..=SLOT_COUNT).find(|&number| {
        let name = slot_name(number);
        all.iter().all(|slot| slot.name != name)
    });
    let Some(number) = missing else {
        let lines: Vec<String> = all.iter().map(line).collect();
        bail!(
            "aucun emplacement libre : cargo xtask slot close <branche> en libère un\n{}",
            lines.join("\n")
        );
    };
    let path = slot_path(primary, number);
    read(
        git(primary)
            .args(["worktree", "add", "--detach"])
            .arg(&path)
            .arg(target),
    )?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    const IDENTITY: [&str; 6] = [
        "-c",
        "user.name=test",
        "-c",
        "user.email=test@example.com",
        "-c",
        "commit.gpgsign=false",
    ];

    fn commit(directory: &Path, message: &str) {
        read(
            git(directory)
                .args(IDENTITY)
                .args(["commit", "--allow-empty", "-m", message]),
        )
        .unwrap();
    }

    pub(super) fn sandbox(name: &str) -> PathBuf {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!(
            "sf-slot-{name}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        read(git(&root).args(["init", "-b", "main"])).unwrap();
        read(git(&root).args(["config", "core.autocrlf", "false"])).unwrap();
        fs::write(root.join(".gitignore"), "/.worktrees\n/target\n").unwrap();
        read(git(&root).args(["add", ".gitignore"])).unwrap();
        commit(&root, "first");
        root
    }

    pub(super) fn cleanup(root: &Path) {
        let _ = fs::remove_dir_all(root);
    }

    fn real(path: &Path) -> PathBuf {
        fs::canonicalize(path).unwrap()
    }

    fn slot_path(root: &Path, number: usize) -> PathBuf {
        root.join(".worktrees").join(format!("slot-{number}"))
    }

    fn head(directory: &Path) -> String {
        read(git(directory).args(["rev-parse", "HEAD"])).unwrap()
    }

    #[test]
    fn opening_a_branch_creates_a_slot_and_reopening_finds_it() {
        let root = sandbox("open");
        let first = open(&root, "feature/a", "HEAD").unwrap();
        assert_eq!(real(&first), real(&slot_path(&root, 1)));
        let all = slots(&root).unwrap();
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].name, "slot-1");
        assert_eq!(all[0].branch.as_deref(), Some("feature/a"));
        assert_eq!(all[0].head, head(&root));
        assert_eq!(all[0].state, State::Taken);
        assert_eq!(line(&all[0]), "slot-1  feature/a");
        let again = open(&root, "feature/a", "HEAD").unwrap();
        assert_eq!(real(&again), real(&first));
        assert_eq!(slots(&root).unwrap().len(), 1);
        let main = open(&root, "main", "HEAD").unwrap();
        assert_eq!(real(&main), real(&root));
        cleanup(&root);
    }

    #[test]
    fn a_closed_slot_is_reused_by_the_next_branch() {
        let root = sandbox("reuse");
        let first = open(&root, "a", "HEAD").unwrap();
        let closed = close(&root, "a").unwrap();
        assert_eq!(real(&closed), real(&first));
        let all = slots(&root).unwrap();
        assert_eq!(all[0].state, State::Free);
        assert_eq!(all[0].branch, None);
        assert_eq!(line(&all[0]), "slot-1  libre");
        assert!(close(&root, "a").is_err());
        let second = open(&root, "b", "HEAD").unwrap();
        assert_eq!(real(&second), real(&first));
        assert_eq!(slots(&root).unwrap().len(), 1);
        read(git(&root).args(["rev-parse", "--verify", "refs/heads/a"])).unwrap();
        cleanup(&root);
    }

    #[test]
    fn the_nearest_free_slot_is_chosen() {
        let root = sandbox("nearest");
        open(&root, "one", "HEAD").unwrap();
        let two = open(&root, "two", "HEAD").unwrap();
        commit(&two, "second");
        commit(&two, "third");
        close(&root, "one").unwrap();
        close(&root, "two").unwrap();
        let near = open(&root, "three", "two").unwrap();
        assert_eq!(real(&near), real(&slot_path(&root, 2)));
        close(&root, "three").unwrap();
        let existing = open(&root, "two", "HEAD").unwrap();
        assert_eq!(real(&existing), real(&slot_path(&root, 2)));
        close(&root, "two").unwrap();
        read(git(&slot_path(&root, 2)).args(["switch", "--detach", "main"])).unwrap();
        let tie = open(&root, "four", "main").unwrap();
        assert_eq!(real(&tie), real(&slot_path(&root, 1)));
        cleanup(&root);
    }

    #[test]
    fn a_dirty_slot_is_neither_closed_nor_reused() {
        let root = sandbox("dirty");
        let first = open(&root, "a", "HEAD").unwrap();
        fs::write(first.join("draft"), "x").unwrap();
        let error = close(&root, "a").unwrap_err().to_string();
        assert!(error.starts_with("modifications non committées dans "));
        let all = slots(&root).unwrap();
        assert_eq!(all[0].state, State::Dirty);
        assert_eq!(line(&all[0]), "slot-1  a (modifié)");
        read(git(&first).args(["switch", "--detach"])).unwrap();
        assert_eq!(slots(&root).unwrap()[0].state, State::Dirty);
        let second = open(&root, "b", "HEAD").unwrap();
        assert_eq!(real(&second), real(&slot_path(&root, 2)));
        assert!(first.join("draft").is_file());
        cleanup(&root);
    }

    #[test]
    fn a_slot_holding_an_unnamed_commit_is_not_free() {
        let root = sandbox("unnamed");
        let first = open(&root, "a", "HEAD").unwrap();
        close(&root, "a").unwrap();
        commit(&first, "orphan");
        let orphan = head(&first);
        let all = slots(&root).unwrap();
        assert_eq!(all[0].state, State::Taken);
        assert_eq!(
            line(&all[0]),
            format!("slot-1  commit sans branche {}", &orphan[..7])
        );
        let second = open(&root, "b", "HEAD").unwrap();
        assert_eq!(real(&second), real(&slot_path(&root, 2)));
        assert_eq!(head(&first), orphan);
        cleanup(&root);
    }

    #[test]
    fn a_fifth_branch_is_refused() {
        let root = sandbox("fifth");
        for branch in ["a", "b", "c", "d"] {
            open(&root, branch, "HEAD").unwrap();
        }
        let error = open(&root, "e", "HEAD").unwrap_err().to_string();
        assert!(error.starts_with(
            "aucun emplacement libre : cargo xtask slot close <branche> en libère un"
        ));
        assert!(error.contains("slot-1  a"));
        assert!(error.contains("slot-4  d"));
        assert!(read(git(&root).args(["rev-parse", "--verify", "refs/heads/e"])).is_err());
        let again = open(&root, "b", "HEAD").unwrap();
        assert_eq!(real(&again), real(&slot_path(&root, 2)));
        cleanup(&root);
    }

    #[test]
    fn refresh_moves_and_warms_only_the_free_slots() {
        let root = sandbox("refresh");
        for branch in ["a", "b", "c"] {
            open(&root, branch, "HEAD").unwrap();
        }
        close(&root, "a").unwrap();
        close(&root, "b").unwrap();
        fs::write(slot_path(&root, 2).join("draft"), "x").unwrap();
        let old = head(&root);
        commit(&root, "second");
        let mut warmed = Vec::new();
        let count = refresh(&root, "main", &mut |path| {
            warmed.push(real(path));
            Ok(())
        })
        .unwrap();
        assert_eq!(count, 1);
        assert_eq!(warmed, [real(&slot_path(&root, 1))]);
        assert_eq!(head(&slot_path(&root, 1)), head(&root));
        assert_eq!(head(&slot_path(&root, 2)), old);
        assert_eq!(head(&slot_path(&root, 3)), old);
        assert_eq!(slots(&root).unwrap()[0].state, State::Free);
        cleanup(&root);
    }

    #[test]
    fn a_slot_deleted_by_hand_is_created_again() {
        let root = sandbox("deleted");
        let first = open(&root, "a", "HEAD").unwrap();
        fs::remove_dir_all(&first).unwrap();
        let second = open(&root, "b", "HEAD").unwrap();
        assert_eq!(real(&second), real(&slot_path(&root, 1)));
        cleanup(&root);
    }

    #[test]
    fn the_branch_of_a_deleted_slot_reopens_in_a_free_one() {
        let root = sandbox("reopen");
        let first = open(&root, "a", "HEAD").unwrap();
        open(&root, "b", "HEAD").unwrap();
        close(&root, "b").unwrap();
        fs::remove_dir_all(&first).unwrap();
        let again = open(&root, "a", "HEAD").unwrap();
        assert_eq!(real(&again), real(&slot_path(&root, 2)));
        cleanup(&root);
    }

    #[test]
    fn an_invalid_branch_name_creates_no_slot() {
        let root = sandbox("invalid");
        read(git(&root).args(["switch", "-c", "other"])).unwrap();
        read(git(&root).args(["switch", "main"])).unwrap();
        for name in ["--help", "a..b", "@{-1}"] {
            let error = open(&root, name, "HEAD").unwrap_err().to_string();
            assert_eq!(error, format!("nom de branche invalide : {name}"));
            assert!(slots(&root).unwrap().is_empty(), "{name}");
            assert!(!root.join(".worktrees").exists(), "{name}");
        }
        cleanup(&root);
    }

    #[test]
    fn refresh_prepares_the_other_slots_after_a_failure() {
        let root = sandbox("failing");
        open(&root, "a", "HEAD").unwrap();
        open(&root, "b", "HEAD").unwrap();
        close(&root, "a").unwrap();
        close(&root, "b").unwrap();
        commit(&root, "second");
        let mut warmed = Vec::new();
        let error = refresh(&root, "main", &mut |path| {
            warmed.push(real(path));
            if path.ends_with("slot-1") {
                bail!("cassé");
            }
            Ok(())
        })
        .unwrap_err()
        .to_string();
        assert_eq!(error, "échec de la préparation de slot-1");
        assert_eq!(
            warmed,
            [real(&slot_path(&root, 1)), real(&slot_path(&root, 2))]
        );
        assert_eq!(head(&slot_path(&root, 2)), head(&root));
        cleanup(&root);
    }

    #[test]
    fn slots_are_shared_by_every_worktree() {
        let root = sandbox("shared");
        let first = open(&root, "a", "HEAD").unwrap();
        commit(&first, "on a");
        assert_eq!(real(&primary_checkout(&first).unwrap()), real(&root));
        let second = open(&first, "b", "HEAD").unwrap();
        assert_eq!(real(&second), real(&slot_path(&root, 2)));
        assert_eq!(head(&second), head(&first));
        assert!(!first.join(".worktrees").exists());
        cleanup(&root);
    }

    fn build(checkout: &Path, marker: &str) {
        fs::create_dir_all(checkout.join("target/debug")).unwrap();
        fs::write(checkout.join("target/debug/marker"), marker).unwrap();
    }

    fn marker(checkout: &Path) -> String {
        fs::read_to_string(checkout.join("target/debug/marker")).unwrap()
    }

    fn date(path: &Path) -> std::time::SystemTime {
        fs::metadata(path).unwrap().modified().unwrap()
    }

    #[test]
    fn a_new_slot_takes_the_target_of_the_nearest_build() {
        let root = sandbox("seeded");
        build(&root, "primary");
        let old = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000);
        clone::set_modified(&root.join(".gitignore"), old).unwrap();
        let first = open(&root, "one", "HEAD").unwrap();
        assert_eq!(marker(&first), "primary");
        assert_eq!(date(&first.join(".gitignore")), old);
        commit(&first, "second");
        build(&first, "one");
        let second = open(&root, "two", "one").unwrap();
        assert_eq!(marker(&second), "one");
        let third = open(&root, "three", "main").unwrap();
        assert_eq!(marker(&third), "primary");
        cleanup(&root);
    }

    fn session(target: &Path, folder: &str, name: &str, hours: u64, now: SystemTime) -> PathBuf {
        let path = target.join(folder).join(name);
        fs::create_dir_all(path.join("s")).unwrap();
        fs::write(path.join("s/cache.bin"), [0; 10]).unwrap();
        clone::set_modified(&path, now - Duration::from_secs(hours * 3600)).unwrap();
        path
    }

    #[test]
    fn the_sweep_keeps_three_builds_per_crate_and_everything_recent() {
        let root = sandbox("sweep");
        let target = root.join("target");
        let now = SystemTime::now();
        let debug = "debug/incremental";
        let web = "wasm32-unknown-emscripten/debug/incremental";
        let old = [7, 8, 9, 10, 11]
            .map(|hours| session(&target, debug, &format!("sf_app-{hours}"), hours, now));
        let recent = [1, 2, 3, 4, 5]
            .map(|hours| session(&target, debug, &format!("sf_game-{hours}"), hours, now));
        let other = [20, 21, 22, 23]
            .map(|hours| session(&target, web, &format!("sf_app-{hours}"), hours, now));
        let tooling = [30, 31, 32, 33].map(|hours| {
            let name = format!("xtask-{hours}");
            session(&target, "outillage/incremental", &name, hours, now)
        });
        fs::write(target.join("CACHEDIR.TAG"), "tag").unwrap();
        assert_eq!(sweep(&target, now).unwrap(), 40);
        assert_eq!(
            old.map(|path| path.exists()),
            [true, true, true, false, false]
        );
        assert_eq!(recent.map(|path| path.exists()), [true; 5]);
        assert_eq!(other.map(|path| path.exists()), [true, true, true, false]);
        assert_eq!(tooling.map(|path| path.exists()), [true, true, true, false]);
        assert_eq!(sweep(&root.join("absent"), now).unwrap(), 0);
        cleanup(&root);
    }

    #[test]
    fn the_sweep_keeps_more_builds_of_the_name_shared_by_the_test_binaries() {
        let root = sandbox("suites");
        let target = root.join("target");
        let now = SystemTime::now();
        let builds: Vec<PathBuf> = (7..24)
            .map(|hours| {
                let name = format!("suite-{hours}");
                session(&target, "debug/incremental", &name, hours, now)
            })
            .collect();
        assert_eq!(sweep(&target, now).unwrap(), 20);
        let kept: Vec<bool> = builds.iter().map(|path| path.exists()).collect();
        assert_eq!(kept, [vec![true; 15], vec![false; 2]].concat());
        cleanup(&root);
    }

    #[test]
    fn opening_a_slot_sweeps_its_target() {
        let root = sandbox("tidy");
        let first = open(&root, "a", "HEAD").unwrap();
        let target = first.join("target");
        let now = SystemTime::now();
        let builds = [7, 8, 9, 10].map(|hours| {
            session(
                &target,
                "debug/incremental",
                &format!("x-{hours}"),
                hours,
                now,
            )
        });
        open(&root, "a", "HEAD").unwrap();
        assert_eq!(builds.map(|path| path.exists()), [true, true, true, false]);
        cleanup(&root);
    }

    #[test]
    fn a_reused_slot_keeps_its_own_target() {
        let root = sandbox("kept");
        let first = open(&root, "a", "HEAD").unwrap();
        assert!(!first.join("target").exists());
        close(&root, "a").unwrap();
        build(&root, "primary");
        open(&root, "b", "HEAD").unwrap();
        assert!(!first.join("target").exists());
        cleanup(&root);
    }

    #[test]
    fn refresh_clones_a_target_for_a_slot_without_one() {
        let root = sandbox("refill");
        let first = open(&root, "a", "HEAD").unwrap();
        close(&root, "a").unwrap();
        build(&root, "primary");
        fs::write(first.join(PARTIAL), "not a folder").unwrap();
        assert_eq!(slots(&root).unwrap()[0].state, State::Free);
        assert_eq!(refresh(&root, "main", &mut |_| Ok(())).unwrap(), 1);
        assert!(!first.join("target").exists());
        fs::remove_file(first.join(PARTIAL)).unwrap();
        fs::create_dir_all(first.join(PARTIAL)).unwrap();
        refresh(&root, "main", &mut |_| Ok(())).unwrap();
        assert_eq!(marker(&first), "primary");
        cleanup(&root);
    }

    #[test]
    fn refresh_leaves_a_slot_taken_while_it_was_warming_another() {
        let root = sandbox("busy");
        open(&root, "a", "HEAD").unwrap();
        open(&root, "b", "HEAD").unwrap();
        close(&root, "a").unwrap();
        close(&root, "b").unwrap();
        let second = slot_path(&root, 2);
        let count = refresh(&root, "main", &mut |_| {
            read(git(&second).args(["switch", "b"])).map(|_| ())
        })
        .unwrap();
        assert_eq!(count, 1);
        assert_eq!(slots(&root).unwrap()[1].branch.as_deref(), Some("b"));
        cleanup(&root);
    }

    #[test]
    fn simultaneous_openings_get_different_slots() {
        let root = sandbox("together");
        let branches = ["a", "b", "c", "d"];
        for branch in branches {
            open(&root, branch, "HEAD").unwrap();
        }
        for branch in branches {
            close(&root, branch).unwrap();
        }
        let mut paths: Vec<PathBuf> = std::thread::scope(|scope| {
            let shared = &root;
            let openings = branches
                .map(|branch| scope.spawn(move || real(&open(shared, branch, "HEAD").unwrap())));
            openings
                .into_iter()
                .map(|opening| opening.join().unwrap())
                .collect()
        });
        paths.sort();
        paths.dedup();
        assert_eq!(paths.len(), SLOT_COUNT);
        cleanup(&root);
    }

    #[test]
    fn git_commands_ignore_the_repository_of_the_caller() {
        let command = git(Path::new("."));
        for name in [
            "GIT_DIR",
            "GIT_WORK_TREE",
            "GIT_INDEX_FILE",
            "GIT_OBJECT_DIRECTORY",
            "GIT_COMMON_DIR",
            "GIT_PREFIX",
        ] {
            assert!(
                command
                    .get_envs()
                    .any(|(key, value)| key == name && value.is_none()),
                "{name}"
            );
        }
    }
}
