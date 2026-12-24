use std::collections::{BTreeMap, HashSet};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

const PROVEN: &str = "proven.bin";
const SECONDS: &str = "seconds.json";
const MOST_KEYS: usize = 1_000_000;
const KEPT_KEYS: usize = 500_000;
const KEY_BYTES: usize = 8;

pub fn shared_folder(root: &Path) -> PathBuf {
    primary_repository(root)
        .unwrap_or_else(|| root.to_path_buf())
        .join("target/xtask")
}

fn primary_repository(root: &Path) -> Option<PathBuf> {
    let link = fs::read_to_string(root.join(".git")).ok()?;
    let private = root.join(link.trim().strip_prefix("gitdir:")?.trim());
    let worktrees = private.parent()?;
    let git = worktrees.parent()?;
    if worktrees.file_name()? != "worktrees" || git.file_name()? != ".git" {
        return None;
    }
    git.parent().map(Path::to_path_buf)
}

pub struct Store {
    folder: PathBuf,
    proven: HashSet<u64>,
    seconds: BTreeMap<String, f64>,
}

impl Store {
    pub fn open(root: &Path) -> Store {
        Store::open_folder(shared_folder(root), MOST_KEYS, KEPT_KEYS)
    }

    fn open_folder(folder: PathBuf, most: usize, kept: usize) -> Store {
        let path = folder.join(PROVEN);
        let bytes = fs::read(&path).unwrap_or_default();
        let (words, rest) = bytes.as_chunks::<KEY_BYTES>();
        let torn = !rest.is_empty();
        let mut keys: Vec<u64> = words.iter().map(|word| u64::from_le_bytes(*word)).collect();
        let crowded = keys.len() > most;
        if crowded {
            keys.drain(..keys.len() - kept);
        }
        if torn || crowded {
            let _ = replace(&path, &encoded(&keys));
        }
        Store {
            proven: keys.into_iter().collect(),
            seconds: read_seconds(&folder),
            folder,
        }
    }

    pub fn is_proven(&self, key: u64) -> bool {
        self.proven.contains(&key)
    }

    pub fn prove(&mut self, keys: &[u64]) -> Result<()> {
        let new: Vec<u64> = keys
            .iter()
            .copied()
            .filter(|&key| self.proven.insert(key))
            .collect();
        if new.is_empty() {
            return Ok(());
        }
        let path = self.folder.join(PROVEN);
        fs::create_dir_all(&self.folder)
            .with_context(|| format!("création de {}", self.folder.display()))?;
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .and_then(|mut file| file.write_all(&encoded(&new)))
            .with_context(|| format!("écriture de {}", path.display()))
    }

    pub fn seconds(&self, test: &str) -> Option<f64> {
        self.seconds.get(test).copied()
    }

    pub fn learn(&mut self, measures: &[(String, f64)]) -> Result<()> {
        if measures.is_empty() {
            return Ok(());
        }
        let mut seconds = read_seconds(&self.folder);
        for (test, measured) in measures {
            let learned = match seconds.get(test) {
                Some(&old) if *measured > old => old * 0.8 + measured * 0.2,
                _ => *measured,
            };
            seconds.insert(test.clone(), (learned * 1000.0).round() / 1000.0);
        }
        fs::create_dir_all(&self.folder)
            .with_context(|| format!("création de {}", self.folder.display()))?;
        let path = self.folder.join(SECONDS);
        replace(&path, &serde_json::to_vec_pretty(&seconds)?)?;
        self.seconds = seconds;
        Ok(())
    }
}

fn encoded(keys: &[u64]) -> Vec<u8> {
    keys.iter().flat_map(|key| key.to_le_bytes()).collect()
}

fn read_seconds(folder: &Path) -> BTreeMap<String, f64> {
    fs::read(folder.join(SECONDS))
        .ok()
        .and_then(|text| serde_json::from_slice(&text).ok())
        .unwrap_or_default()
}

fn replace(path: &Path, content: &[u8]) -> Result<()> {
    let draft = path.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&draft, content)
        .and_then(|()| fs::rename(&draft, path))
        .with_context(|| format!("écriture de {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Root(PathBuf);

    impl Root {
        fn new(name: &str) -> Root {
            let root =
                std::env::temp_dir().join(format!("xtask-store-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            fs::create_dir_all(&root).unwrap();
            Root(root)
        }

        fn proven(&self) -> PathBuf {
            self.0.join("target/xtask").join(PROVEN)
        }
    }

    impl Drop for Root {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn verdicts_and_durations_survive_a_round_trip() {
        let root = Root::new("round");
        let mut store = Store::open(&root.0);
        assert!(!store.is_proven(7));
        store.prove(&[7, 9]).unwrap();
        store.learn(&[("a b".into(), 1.23456)]).unwrap();
        let again = Store::open(&root.0);
        assert!(again.is_proven(7) && again.is_proven(9) && !again.is_proven(8));
        assert_eq!(again.seconds("a b"), Some(1.235));
        assert_eq!(again.seconds("other"), None);
    }

    #[test]
    fn a_torn_end_is_ignored_and_does_not_shift_later_keys() {
        let root = Root::new("torn");
        Store::open(&root.0).prove(&[1]).unwrap();
        let mut file = OpenOptions::new().append(true).open(root.proven()).unwrap();
        file.write_all(&[5, 5, 5]).unwrap();
        let mut store = Store::open(&root.0);
        assert!(store.is_proven(1));
        store.prove(&[2]).unwrap();
        let again = Store::open(&root.0);
        assert!(again.is_proven(1) && again.is_proven(2));
    }

    #[test]
    fn two_open_stores_add_to_each_other() {
        let root = Root::new("shared");
        let mut first = Store::open(&root.0);
        let mut second = Store::open(&root.0);
        first.prove(&[1]).unwrap();
        second.prove(&[2]).unwrap();
        first.learn(&[("one".into(), 1.0)]).unwrap();
        second.learn(&[("two".into(), 2.0)]).unwrap();
        let again = Store::open(&root.0);
        assert!(again.is_proven(1) && again.is_proven(2));
        assert_eq!(again.seconds("one"), Some(1.0));
        assert_eq!(again.seconds("two"), Some(2.0));
    }

    #[test]
    fn a_crowded_register_keeps_the_latest_keys() {
        let root = Root::new("crowded");
        Store::open(&root.0).prove(&[1, 2, 3, 4, 5]).unwrap();
        let store = Store::open_folder(shared_folder(&root.0), 4, 2);
        assert!(!store.is_proven(3) && store.is_proven(4) && store.is_proven(5));
        assert_eq!(fs::metadata(root.proven()).unwrap().len(), 16);
    }

    #[test]
    fn a_shorter_measure_wins_and_a_longer_one_counts_for_a_fifth() {
        let root = Root::new("durations");
        let mut store = Store::open(&root.0);
        store.learn(&[("test".into(), 1.0)]).unwrap();
        store.learn(&[("test".into(), 2.0)]).unwrap();
        assert_eq!(store.seconds("test"), Some(1.2));
        store.learn(&[("test".into(), 0.5)]).unwrap();
        assert_eq!(store.seconds("test"), Some(0.5));
    }

    #[test]
    fn unreadable_files_give_an_empty_store() {
        let root = Root::new("unreadable");
        fs::create_dir_all(root.proven()).unwrap();
        fs::write(root.0.join("target/xtask").join(SECONDS), "[1, 2").unwrap();
        let store = Store::open(&root.0);
        assert!(!store.is_proven(0));
        assert_eq!(store.seconds("test"), None);
    }

    #[test]
    fn every_worktree_shares_the_folder_of_the_primary_repository() {
        let root = Root::new("worktree");
        let primary = root.0.join("primary");
        let slot = root.0.join("slot");
        fs::create_dir_all(primary.join(".git/worktrees/slot")).unwrap();
        fs::create_dir_all(&slot).unwrap();
        assert_eq!(shared_folder(&primary), primary.join("target/xtask"));
        let private = primary.join(".git/worktrees/slot");
        fs::write(
            slot.join(".git"),
            format!("gitdir: {}\n", private.display()),
        )
        .unwrap();
        assert_eq!(shared_folder(&slot), primary.join("target/xtask"));
        fs::write(slot.join(".git"), "gitdir: /elsewhere/.git/modules/x\n").unwrap();
        assert_eq!(shared_folder(&slot), slot.join("target/xtask"));
    }
}
