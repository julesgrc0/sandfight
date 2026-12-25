use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::binaries::{Built, TestBinary};
use super::keys::{self, Keys, Memory};
use super::parallel;
use super::sessions::sessions;
use crate::children::Cancel;
use crate::run::workspace_root;

const BASE: &str = r#"
use std::hint::black_box;
use std::sync::atomic::AtomicU8;

static LIMIT: u32 = 5;
static ROOM: [AtomicU8; 64] = [const { AtomicU8::new(0) }; 64];
const WORD: &[&std::ffi::CStr] = &[c"alpha"];
const TABLE: &[u16] = &[10, 20, 30];

fn only_a() -> u32 {
    black_box(1)
}

trait Speak {
    fn speak(&self) -> u32;
}

struct Dog;

impl Speak for Dog {
    fn speak(&self) -> u32 {
        black_box(2)
    }
}

fn even(value: u32) -> bool {
    if value == 0 { true } else { odd(value - 1) }
}

fn odd(value: u32) -> bool {
    if value == 0 { black_box(false) } else { even(value - 1) }
}

fn first() {
    black_box(11);
}

fn second() {
    black_box(12);
}

#[test]
fn a() {
    assert!(only_a() < 100);
    black_box(&LIMIT);
    black_box(&ROOM);
}

#[test]
fn b() {
    let speaker: &dyn Speak = black_box(&Dog);
    assert!(speaker.speak() < 100);
    black_box(WORD);
    black_box(TABLE);
}

#[test]
fn c() {
    black_box(even(black_box(4)));
    first();
    second();
}
"#;

struct Rig(PathBuf);

impl Rig {
    fn new(name: &str) -> Rig {
        let folder = std::env::temp_dir().join(format!("xtask-keys-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        Rig(folder)
    }

    fn compile(&self, variant: &str, source: &str) -> Built {
        let home = self.0.join(variant);
        let directory = home.join("crate");
        for folder in ["crate", "out", "fingerprint"] {
            fs::create_dir_all(home.join(folder)).unwrap();
        }
        fs::write(directory.join("lib.rs"), source).unwrap();
        fs::write(home.join("fingerprint/invoked.timestamp"), "").unwrap();
        let executable = home.join("out/rig");
        let status = Command::new("rustc")
            .current_dir(workspace_root())
            .args(["--test", "--edition", "2024", "--crate-name", "rig"])
            .args(["-C", "debuginfo=line-tables-only", "-C"])
            .arg(format!(
                "incremental={}",
                home.join("incremental").display()
            ))
            .arg(format!("--remap-path-prefix={}=rig", directory.display()))
            .arg("-o")
            .arg(&executable)
            .arg(directory.join("lib.rs"))
            .status()
            .unwrap();
        assert!(status.success(), "{variant}");
        Built {
            binaries: vec![TestBinary {
                name: "rig::rig".into(),
                crate_name: "rig".into(),
                executable,
                directory,
            }],
            libraries: Vec::new(),
            foreign: Vec::new(),
        }
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn by_name(found: &Keys) -> BTreeMap<String, u64> {
    found
        .tests
        .iter()
        .map(|test| (test.name.clone(), test.key))
        .collect()
}

fn read(root: &Path, built: &Built, memory: &mut Memory) -> Keys {
    keys::keys(root, built, memory, &Cancel::never()).unwrap()
}

fn keys_of(root: &Path, built: &Built) -> BTreeMap<String, u64> {
    by_name(&read(root, built, &mut Memory::default()))
}

fn variant(from: &str, to: &str) -> String {
    assert!(BASE.contains(from), "{from}");
    BASE.replacen(from, to, 1)
}

#[test]
fn a_key_changes_exactly_when_what_the_test_reaches_changes() {
    let variants: Vec<(&str, String, &[&str])> = vec![
        ("base", BASE.to_string(), &[]),
        ("comment", format!("\n// note\n{BASE}"), &[]),
        ("copy", BASE.to_string(), &[]),
        ("body", variant("black_box(1)", "black_box(7)"), &["a"]),
        ("vtable", variant("black_box(2)", "black_box(8)"), &["b"]),
        ("text", variant("c\"alpha\"", "c\"omega\""), &["b"]),
        (
            "static and array",
            variant("u32 = 5", "u32 = 6").replacen("20, 30", "25, 30", 1),
            &["a", "b"],
        ),
        (
            "bss",
            variant(
                "64] = [const { AtomicU8::new(0) }; 64]",
                "96] = [const { AtomicU8::new(0) }; 96]",
            ),
            &["a"],
        ),
        (
            "recursion",
            variant("black_box(false)", "black_box(true)"),
            &["c"],
        ),
        (
            "panics",
            variant("#[test]\nfn c()", "#[test]\n#[should_panic]\nfn c()"),
            &["c"],
        ),
        (
            "order",
            variant("first();\n    second();", "second();\n    first();"),
            &["c"],
        ),
    ];
    let rig = Rig::new("variants");
    let found = parallel(&variants, 4, |(name, source, _)| {
        let built = rig.compile(&name.replace(' ', "-"), source);
        assert!(!sessions(&built.binaries[0]).is_empty(), "{name}");
        keys_of(&rig.0.join(name.replace(' ', "-")), &built)
    });
    let base = &found[0];
    assert_eq!(base.len(), 3);
    for ((name, _, expected), keys) in variants.iter().zip(&found) {
        let changed: Vec<&str> = keys
            .iter()
            .filter(|(test, key)| base[*test] != **key)
            .map(|(test, _)| test.as_str())
            .collect();
        assert_eq!(changed, *expected, "{name}");
    }
}

#[test]
fn only_a_test_that_reads_files_follows_the_files_of_its_crate() {
    let rig = Rig::new("files");
    let built = rig.compile(
        "reads",
        r#"
#[test]
fn reads() {
    let _ = std::fs::read("data.txt");
}

#[test]
fn pure() {
    assert_eq!(std::hint::black_box(1), 1);
}
"#,
    );
    let root = rig.0.join("reads");
    let data = built.binaries[0].directory.join("data.txt");
    fs::write(&data, "1").unwrap();
    let first = keys_of(&root, &built);
    fs::write(&data, "2").unwrap();
    let second = keys_of(&root, &built);
    assert_ne!(first["reads"], second["reads"]);
    assert_eq!(first["pure"], second["pure"]);

    let mut memory = Memory::default();
    read(&root, &built, &mut memory);
    let found = read(&root, &built, &mut memory);
    assert_eq!(by_name(&found), second);
    assert!(found.still_true());
    assert!(found.rewritten().is_empty());
    fs::write(&data, "3").unwrap();
    let names: Vec<&str> = found
        .rewritten()
        .into_iter()
        .map(|test| found.tests[test].name.as_str())
        .collect();
    assert_eq!(names, ["reads"]);

    let stamp = root.join("fingerprint/invoked.timestamp");
    std::thread::sleep(std::time::Duration::from_millis(20));
    fs::write(&stamp, "").unwrap();
    assert!(sessions(&built.binaries[0]).is_empty(), "objets perimes");
    assert_ne!(keys_of(&root, &built)["pure"], second["pure"]);
    fs::remove_file(&stamp).unwrap();
    assert!(sessions(&built.binaries[0]).is_empty(), "sans repere");

    fs::write(&built.binaries[0].executable, "replaced").unwrap();
    assert!(!found.still_true());
}
