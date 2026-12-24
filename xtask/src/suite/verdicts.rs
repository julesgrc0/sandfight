use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hasher};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use super::binaries::TestBinary;

const RUN_TIME_MARKERS: [&str; 6] = [
    "CARGO_MANIFEST_DIR",
    "SOURCE_DIR",
    "std::fs",
    "fs::",
    "File::",
    "OpenOptions",
];

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Record {
    pub fingerprint: Option<String>,
    pub unproven: Vec<String>,
    pub seconds: BTreeMap<String, f64>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Verdicts(pub BTreeMap<String, Record>);

impl Verdicts {
    pub fn load(path: &Path) -> Verdicts {
        std::fs::read(path)
            .ok()
            .and_then(|text| serde_json::from_slice(&text).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("création de {}", parent.display()))?;
        }
        let text = serde_json::to_vec_pretty(self)?;
        std::fs::write(path, text).with_context(|| format!("écriture de {}", path.display()))
    }
}

pub fn fingerprint(binary: &TestBinary) -> Result<Option<String>> {
    if binary.name.starts_with("xtask::") {
        return Ok(None);
    }
    let mut hasher = DefaultHasher::new();
    hash_content(&mut hasher, &read(&binary.executable)?);
    let mut files = Vec::new();
    collect_files(&binary.directory, &mut files)?;
    files.sort();
    let reads_files = reads_files_at_run_time(&files)?;
    for file in &files {
        let relative = file.strip_prefix(&binary.directory).unwrap_or(file);
        if reads_files || relative.to_string_lossy().contains("proptest-regressions") {
            hash_content(&mut hasher, relative.as_os_str().as_encoded_bytes());
            hash_content(&mut hasher, &read(file)?);
        }
    }
    Ok(Some(format!("{:016x}", hasher.finish())))
}

fn read(path: &Path) -> Result<Vec<u8>> {
    std::fs::read(path).with_context(|| format!("lecture de {}", path.display()))
}

fn hash_content(hasher: &mut DefaultHasher, content: &[u8]) {
    hasher.write_usize(content.len());
    hasher.write(content);
}

fn collect_files(directory: &Path, files: &mut Vec<PathBuf>) -> Result<()> {
    let entries = std::fs::read_dir(directory)
        .with_context(|| format!("lecture de {}", directory.display()))?;
    for entry in entries {
        let path = entry?.path();
        if path.is_dir() {
            collect_files(&path, files)?;
        } else {
            files.push(path);
        }
    }
    Ok(())
}

fn reads_files_at_run_time(files: &[PathBuf]) -> Result<bool> {
    for file in files {
        if file.extension().is_some_and(|extension| extension == "rs") {
            let source = read(file)?;
            let source = String::from_utf8_lossy(&source);
            if RUN_TIME_MARKERS
                .iter()
                .any(|marker| source.contains(marker))
            {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    struct Fake(PathBuf);

    impl Fake {
        fn new(name: &str, source: &str) -> Fake {
            let root =
                std::env::temp_dir().join(format!("xtask-verdicts-{name}-{}", std::process::id()));
            let fake = Fake(root);
            fake.write("binary", "one");
            fake.write("src/lib.rs", source);
            fake.write("data/value.txt", "1");
            fake
        }

        fn write(&self, path: &str, content: &str) {
            let path = self.0.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, content).unwrap();
        }

        fn fingerprint(&self) -> String {
            let binary = TestBinary {
                name: "fake::fake".into(),
                executable: self.0.join("binary"),
                directory: self.0.clone(),
            };
            fingerprint(&binary).unwrap().unwrap()
        }
    }

    impl Drop for Fake {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn changing_a_file_read_at_run_time_changes_the_fingerprint() {
        let fake = Fake::new("reads", r#"fn value() { fs::read("data/value.txt"); }"#);
        let first = fake.fingerprint();
        fake.write("data/value.txt", "2");
        assert_ne!(fake.fingerprint(), first);
        fake.write("data/value.txt", "1");
        assert_eq!(fake.fingerprint(), first);
        fake.write("binary", "two");
        assert_ne!(fake.fingerprint(), first);
    }

    #[test]
    fn a_crate_that_reads_no_file_is_identified_by_its_binary_alone() {
        let fake = Fake::new("pure", "fn value() {}");
        let first = fake.fingerprint();
        fake.write("data/value.txt", "2");
        assert_eq!(fake.fingerprint(), first);
    }

    #[test]
    fn every_form_of_file_access_is_noticed() {
        let sources = [
            "use std::fs::{read_to_string};",
            "use std::{fs::read_to_string};",
            "fn value() { OpenOptions::new(); }",
            r#"fn value() { fs::metadata("data/value.txt"); }"#,
            "fn value() { File::options(); }",
        ];
        for (index, source) in sources.iter().enumerate() {
            let fake = Fake::new(&format!("access-{index}"), source);
            let first = fake.fingerprint();
            fake.write("data/value.txt", "2");
            assert_ne!(fake.fingerprint(), first, "{source}");
        }
    }

    #[test]
    fn a_proptest_regression_always_counts() {
        let fake = Fake::new("regression", "fn value() {}");
        let first = fake.fingerprint();
        fake.write("proptest-regressions/lib.txt", "cc 1");
        let added = fake.fingerprint();
        assert_ne!(added, first);
        fake.write("proptest-regressions/lib.txt", "cc 2");
        let changed = fake.fingerprint();
        assert_ne!(changed, added);
        fake.write("data/value.txt", "2");
        assert_eq!(fake.fingerprint(), changed);
    }

    #[test]
    fn an_unreadable_register_is_empty() {
        let fake = Fake::new("unreadable", "");
        assert_eq!(
            Verdicts::load(&fake.0.join("absent.json")),
            Verdicts::default()
        );
        fake.write("old.json", "[1, 2");
        assert_eq!(
            Verdicts::load(&fake.0.join("old.json")),
            Verdicts::default()
        );
    }

    #[test]
    fn a_register_survives_a_round_trip() {
        let fake = Fake::new("round", "");
        let record = Record {
            fingerprint: Some("a".into()),
            unproven: vec!["slow".into()],
            seconds: BTreeMap::from([("slow".into(), 3.0)]),
        };
        let verdicts = Verdicts(BTreeMap::from([("sf-game::mapgen".into(), record)]));
        let path = fake.0.join("target/xtask/verdicts.json");
        verdicts.save(&path).unwrap();
        assert_eq!(Verdicts::load(&path), verdicts);
    }
}
