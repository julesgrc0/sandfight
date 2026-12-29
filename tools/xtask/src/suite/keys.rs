use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::fs;
use std::num::NonZero;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::thread;
use std::time::SystemTime;

use anyhow::{Context, Result, anyhow};
use serde_json::Value;

use super::binaries::{Built, TestBinary};
use super::graph::Graph;
use super::objects::{self, FILES, OUTSIDE, REGRESSIONS, Unit, hash_of};
use super::parallel;
use super::scope::{self, Contents};
use super::sessions::sessions;
use crate::children::{self, Cancel, Stderr, Stopped};

const SCHEMA: u32 = 3;
const UNIT_DIGITS: usize = 16;
const PROPTEST_PREFIX: &str = "PROPTEST_";

const RUN_TIME_MARKERS: [&str; 6] = [
    "CARGO_MANIFEST_DIR",
    "source_dir",
    "std::fs",
    "fs::",
    "File::",
    "OpenOptions",
];

#[derive(Clone, Debug, PartialEq)]
pub struct Keyed {
    pub binary: usize,
    pub name: String,
    pub ignored: bool,
    pub key: u64,
}

pub struct Keys {
    pub tests: Vec<Keyed>,
    witness: Witness,
    root: PathBuf,
    followed: Vec<(usize, PathBuf)>,
    digests: HashMap<PathBuf, u64>,
}

impl Keys {
    pub fn still_true(&self) -> bool {
        Witness::record(&self.witness.binaries, &self.witness.libraries) == self.witness
    }

    pub fn rewritten(&self) -> HashSet<usize> {
        let mut scopes = Scopes::new(&self.root);
        self.followed
            .iter()
            .filter(|(_, directory)| {
                scopes.files(directory).ok().as_ref() != self.digests.get(directory)
            })
            .map(|(test, _)| *test)
            .collect()
    }
}

#[derive(PartialEq)]
struct Witness {
    binaries: Vec<TestBinary>,
    libraries: Vec<PathBuf>,
    stamps: Vec<Option<(SystemTime, u64)>>,
    sessions: Vec<Vec<PathBuf>>,
}

impl Witness {
    fn record(binaries: &[TestBinary], libraries: &[PathBuf]) -> Witness {
        let stamps = binaries
            .iter()
            .map(|binary| &binary.executable)
            .chain(libraries)
            .map(|path| stamp(path))
            .collect();
        Witness {
            binaries: binaries.to_vec(),
            libraries: libraries.to_vec(),
            stamps,
            sessions: parallel(binaries, threads(), sessions),
        }
    }
}

fn stamp(path: &Path) -> Option<(SystemTime, u64)> {
    let metadata = fs::metadata(path).ok()?;
    Some((metadata.modified().ok()?, metadata.len()))
}

fn threads() -> usize {
    thread::available_parallelism().map_or(1, NonZero::get)
}

struct Listed {
    name: String,
    ignored: bool,
    positions: [u64; 4],
}

#[derive(Default)]
struct Code {
    parsed: Vec<(Option<usize>, Arc<Vec<Unit>>)>,
}

type Stamp = Option<(SystemTime, u64)>;

#[derive(Default)]
pub struct Memory {
    objects: HashMap<PathBuf, (Stamp, Arc<Vec<Unit>>)>,
}

impl Memory {
    pub fn forget_removed_files(&mut self) {
        self.objects.retain(|path, _| path.exists());
    }
}

enum Source {
    Library(PathBuf),
    Object(usize, PathBuf),
}

impl Source {
    fn path(&self) -> &Path {
        match self {
            Source::Library(path) | Source::Object(_, path) => path,
        }
    }
}

pub fn keys(
    root: &Path,
    built: &Built,
    memory: &mut Memory,
    cancel: &Cancel,
) -> Result<Keys, Stopped> {
    let witness = Witness::record(&built.binaries, &built.libraries);
    let listings = parallel(&built.binaries, threads(), |binary| list(binary, cancel))
        .into_iter()
        .collect::<Result<Vec<_>, _>>()?;
    let code = if cfg!(target_os = "linux") {
        read_code(&witness.sessions, &built.libraries, memory)
    } else {
        Code::default()
    };
    cancel.check()?;
    let mut keys = Keys {
        tests: Vec::new(),
        witness,
        root: root.to_path_buf(),
        followed: Vec::new(),
        digests: HashMap::new(),
    };
    keyed(root, built, &listings, &code, &mut keys)?;
    Ok(keys)
}

fn list(binary: &TestBinary, cancel: &Cancel) -> Result<Vec<Listed>, Stopped> {
    let output = children::output(
        Command::new(&binary.executable)
            .current_dir(&binary.directory)
            .env("CARGO_MANIFEST_DIR", &binary.directory)
            .env("RUSTC_BOOTSTRAP", "1")
            .args(["--list", "--format=json", "-Zunstable-options"]),
        cancel,
        Stderr::Captured,
    )?;
    let messages: Vec<Value> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter(|line| line.starts_with('{'))
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect();
    let complete = messages
        .iter()
        .any(|message| message["type"] == "suite" && message["event"] == "completed");
    if !output.status.success() || !complete {
        return Err(anyhow!("échec : liste des tests de {}", binary.name).into());
    }
    Ok(messages.iter().filter_map(listed).collect())
}

fn listed(message: &Value) -> Option<Listed> {
    if message["type"] != "test" || message["event"] != "discovered" {
        return None;
    }
    Some(Listed {
        name: message["name"].as_str()?.to_string(),
        ignored: message["ignore"] == true,
        positions: ["start_line", "start_col", "end_line", "end_col"]
            .map(|field| message[field].as_u64().unwrap_or(u64::MAX)),
    })
}

fn read_code(sessions: &[Vec<PathBuf>], libraries: &[PathBuf], memory: &mut Memory) -> Code {
    let mut sources: Vec<Source> = libraries.iter().cloned().map(Source::Library).collect();
    let mut unreadable = vec![false; sessions.len()];
    for (binary, folders) in sessions.iter().enumerate() {
        for folder in folders {
            match objects_in(folder) {
                Some(found) => {
                    sources.extend(found.into_iter().map(|path| Source::Object(binary, path)));
                }
                None => unreadable[binary] = true,
            }
        }
    }
    let parsed = parallel(&sources, threads(), |source| {
        let stamp = stamp(source.path());
        match memory.objects.get(source.path()) {
            Some((known, units)) if stamp.is_some() && *known == stamp => {
                Some((stamp, Arc::clone(units)))
            }
            _ => parse(source).map(|units| (stamp, Arc::new(units))),
        }
    });
    let read = sources
        .iter()
        .zip(&parsed)
        .filter_map(|(source, read)| Some((source.path().to_path_buf(), read.clone()?)));
    memory.objects.extend(read);
    if sources
        .iter()
        .zip(&parsed)
        .any(|(source, read)| matches!(source, Source::Library(_)) && read.is_none())
    {
        return Code::default();
    }
    for (source, read) in sources.iter().zip(&parsed) {
        if let (Source::Object(binary, _), None) = (source, read) {
            unreadable[*binary] = true;
        }
    }
    let parsed = sources
        .iter()
        .zip(parsed)
        .filter_map(|(source, read)| {
            let owner = match source {
                Source::Library(_) => None,
                Source::Object(binary, _) => Some(*binary).filter(|&binary| !unreadable[binary]),
            };
            Some((owner, read?.1))
        })
        .collect();
    Code { parsed }
}

fn objects_in(folder: &Path) -> Option<Vec<PathBuf>> {
    let mut found = Vec::new();
    for entry in fs::read_dir(folder).ok()? {
        let path = entry.ok()?.path();
        if path.extension().is_some_and(|extension| extension == "o") {
            found.push(path);
        }
    }
    found.sort();
    Some(found)
}

fn parse(source: &Source) -> Option<Vec<Unit>> {
    match source {
        Source::Library(path) => objects::library(&fs::read(path).ok()?),
        Source::Object(_, path) => Some(vec![objects::object(&fs::read(path).ok()?)?]),
    }
}

fn keyed(
    root: &Path,
    built: &Built,
    listings: &[Vec<Listed>],
    code: &Code,
    keys: &mut Keys,
) -> Result<()> {
    let units: Vec<(Option<usize>, &Unit)> = code
        .parsed
        .iter()
        .flat_map(|(owner, units)| units.iter().map(|unit| (*owner, unit)))
        .collect();
    let contents: Vec<&Unit> = units.iter().map(|(_, unit)| *unit).collect();
    let graph = Graph::new(&contents);
    let solved = graph.solve();
    let starters = graph.starters(&solved);
    let descriptors = descriptors(&units);
    let mut scopes = Scopes::new(root);
    let proptest = proptest_setting(std::env::vars_os());
    for (number, (binary, listing)) in built.binaries.iter().zip(listings).enumerate() {
        let own_crate = binary.directory == root.join("tools/xtask");
        let mut fallback = None;
        let unit = unit_name(&binary.executable);
        for test in listing {
            let found = descriptors
                .get(&(number, test.name.as_str()))
                .filter(|_| unit.is_some())
                .and_then(|homes| match homes[..] {
                    [(unit, node)] => graph.descriptor(&solved, unit, node, test.positions),
                    _ => None,
                });
            let key = if let Some((descriptor, touches)) = found {
                let reads = touches & FILES != 0 || own_crate && touches & OUTSIDE != 0;
                let files = reads.then(|| scopes.files(&binary.directory)).transpose()?;
                if reads {
                    keys.followed
                        .push((keys.tests.len(), binary.directory.clone()));
                }
                let regressions = (touches & REGRESSIONS != 0)
                    .then(|| scopes.regressions(&binary.directory))
                    .transpose()?;
                hash_of((
                    SCHEMA,
                    proptest,
                    unit,
                    &starters,
                    &binary.name,
                    &test.name,
                    descriptor,
                    files,
                    regressions,
                ))
            } else {
                let proof = match fallback {
                    Some(proof) => proof,
                    None => *fallback.insert(BinaryProof::of(binary, own_crate, &mut scopes)?),
                };
                if proof.files.is_some() {
                    keys.followed
                        .push((keys.tests.len(), binary.directory.clone()));
                }
                proof.key(&binary.name, &test.name, proptest)
            };
            keys.tests.push(Keyed {
                binary: number,
                name: test.name.clone(),
                ignored: test.ignored,
                key,
            });
        }
    }
    keys.digests = scopes.files;
    Ok(())
}

fn descriptors<'a>(
    units: &[(Option<usize>, &'a Unit)],
) -> HashMap<(usize, &'a str), Vec<(usize, u32)>> {
    let mut found: HashMap<(usize, &str), Vec<(usize, u32)>> = HashMap::new();
    for (unit, &(owner, content)) in units.iter().enumerate() {
        let Some(owner) = owner else {
            continue;
        };
        for (node, content) in (0..).zip(&content.nodes) {
            for text in content.descriptor.iter().flat_map(|own| &own.texts) {
                let homes = found.entry((owner, text)).or_default();
                if homes.last() != Some(&(unit, node)) {
                    homes.push((unit, node));
                }
            }
        }
    }
    found
}

struct Scopes<'a> {
    root: &'a Path,
    files: HashMap<PathBuf, u64>,
    regressions: HashMap<PathBuf, u64>,
}

impl<'a> Scopes<'a> {
    fn new(root: &'a Path) -> Scopes<'a> {
        Scopes {
            root,
            files: HashMap::new(),
            regressions: HashMap::new(),
        }
    }

    fn files(&mut self, directory: &Path) -> Result<u64> {
        if let Some(&digest) = self.files.get(directory) {
            return Ok(digest);
        }
        let digest = hash_of(scope::files(self.root, directory)?);
        self.files.insert(directory.to_path_buf(), digest);
        Ok(digest)
    }

    fn regressions(&mut self, directory: &Path) -> Result<u64> {
        if let Some(&digest) = self.regressions.get(directory) {
            return Ok(digest);
        }
        let digest = hash_of(scope::regressions(directory)?);
        self.regressions.insert(directory.to_path_buf(), digest);
        Ok(digest)
    }
}

#[derive(Clone, Copy)]
struct BinaryProof {
    content: u64,
    regressions: u64,
    files: Option<u64>,
}

impl BinaryProof {
    fn of(binary: &TestBinary, own_crate: bool, scopes: &mut Scopes) -> Result<BinaryProof> {
        let content = fs::read(&binary.executable)
            .with_context(|| format!("lecture de {}", binary.executable.display()))?;
        let reads =
            own_crate || reads_files_at_run_time(&scope::files(scopes.root, &binary.directory)?);
        Ok(BinaryProof {
            content: hash_of(content),
            regressions: scopes.regressions(&binary.directory)?,
            files: reads.then(|| scopes.files(&binary.directory)).transpose()?,
        })
    }

    fn key(&self, binary: &str, test: &str, proptest: u64) -> u64 {
        hash_of((
            SCHEMA,
            proptest,
            self.content,
            binary,
            test,
            self.regressions,
            self.files,
        ))
    }
}

fn unit_name(executable: &Path) -> Option<&str> {
    let name = executable.file_stem()?.to_str()?;
    let (_, unit) = name.rsplit_once('-')?;
    (unit.len() == UNIT_DIGITS && unit.bytes().all(|byte| byte.is_ascii_hexdigit())).then_some(name)
}

fn proptest_setting(variables: impl IntoIterator<Item = (OsString, OsString)>) -> u64 {
    let mut kept: Vec<(OsString, OsString)> = variables
        .into_iter()
        .filter(|(name, _)| {
            name.to_str()
                .is_some_and(|name| name.starts_with(PROPTEST_PREFIX))
        })
        .collect();
    kept.sort();
    hash_of(kept)
}

fn reads_files_at_run_time(files: &Contents) -> bool {
    files
        .iter()
        .filter(|(path, _)| path.extension().is_some_and(|extension| extension == "rs"))
        .any(|(_, content)| {
            let source = String::from_utf8_lossy(content);
            RUN_TIME_MARKERS
                .iter()
                .any(|marker| source.contains(marker))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake(PathBuf);

    impl Fake {
        fn new(name: &str, source: &str) -> Fake {
            let root =
                std::env::temp_dir().join(format!("xtask-binary-{name}-{}", std::process::id()));
            let fake = Fake(root);
            fake.write("target/binary", "one");
            fake.write("src/lib.rs", source);
            fake.write("data/value.txt", "1");
            fake
        }

        fn write(&self, path: &str, content: &str) {
            let path = self.0.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, content).unwrap();
        }

        fn key(&self) -> u64 {
            let binary = TestBinary {
                name: "fake::fake".into(),
                crate_name: "fake".into(),
                executable: self.0.join("target/binary"),
                directory: self.0.clone(),
            };
            let mut scopes = Scopes::new(&self.0);
            BinaryProof::of(&binary, false, &mut scopes)
                .unwrap()
                .key(&binary.name, "test", 0)
        }
    }

    impl Drop for Fake {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn changing_a_file_read_at_run_time_changes_the_binary_key() {
        let fake = Fake::new("reads", r#"fn value() { fs::read("data/value.txt"); }"#);
        let first = fake.key();
        fake.write("data/value.txt", "2");
        assert_ne!(fake.key(), first);
        fake.write("data/value.txt", "1");
        assert_eq!(fake.key(), first);
        fake.write("target/binary", "two");
        assert_ne!(fake.key(), first);
    }

    #[test]
    fn a_crate_that_reads_no_file_is_identified_by_its_binary_alone() {
        let fake = Fake::new("pure", "fn value() {}");
        let first = fake.key();
        fake.write("data/value.txt", "2");
        assert_eq!(fake.key(), first);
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
            let first = fake.key();
            fake.write("data/value.txt", "2");
            assert_ne!(fake.key(), first, "{source}");
        }
    }

    #[test]
    fn only_a_name_carrying_the_unit_fingerprint_allows_a_key_per_test() {
        let named = |path: &str| unit_name(Path::new(path)).map(str::to_string);
        assert_eq!(
            named("/t/out/suite-f40ae35e54fc33f7"),
            Some("suite-f40ae35e54fc33f7".into())
        );
        assert_eq!(
            named("/t/out/sf-signal-f40ae35e54fc33f7.exe"),
            Some("sf-signal-f40ae35e54fc33f7".into())
        );
        for other in [
            "/t/suite",
            "/t/suite-f40ae35e54fc33f",
            "/t/suite-g40ae35e54fc33f7",
        ] {
            assert_eq!(named(other), None, "{other}");
        }
    }

    #[test]
    fn proptest_variables_enter_every_key() {
        let of = |pairs: &[(&str, &str)]| {
            proptest_setting(
                pairs
                    .iter()
                    .map(|(name, value)| (name.into(), value.into())),
            )
        };
        assert_eq!(of(&[("HOME", "/a")]), of(&[]));
        assert_ne!(of(&[("PROPTEST_CASES", "5000")]), of(&[]));
        assert_ne!(
            of(&[("PROPTEST_CASES", "5000")]),
            of(&[("PROPTEST_CASES", "5")])
        );
        let proof = BinaryProof {
            content: 1,
            regressions: 2,
            files: None,
        };
        assert_ne!(proof.key("a", "b", 1), proof.key("a", "b", 2));
    }

    #[test]
    fn a_proptest_regression_always_counts() {
        let fake = Fake::new("regression", "fn value() {}");
        let first = fake.key();
        fake.write("proptest-regressions/lib.txt", "cc 1");
        let added = fake.key();
        assert_ne!(added, first);
        fake.write("proptest-regressions/lib.txt", "cc 2");
        let changed = fake.key();
        assert_ne!(changed, added);
        fake.write("data/value.txt", "2");
        assert_eq!(fake.key(), changed);
    }
}
