use std::path::{Path, PathBuf};

use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TestBinary {
    pub name: String,
    pub crate_name: String,
    pub executable: PathBuf,
    pub directory: PathBuf,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Built {
    pub binaries: Vec<TestBinary>,
    pub libraries: Vec<PathBuf>,
    pub foreign: Vec<String>,
}

pub fn parse_artifacts(root: &Path, messages: &str) -> Built {
    let mut built = Built::default();
    let artifacts = messages
        .lines()
        .filter(|line| line.starts_with('{'))
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|message| message["reason"] == "compiler-artifact");
    for artifact in artifacts {
        if artifact["profile"]["test"] == true {
            built.binaries.extend(test_binary(&artifact));
        } else {
            built.add_libraries(root, &artifact);
        }
    }
    built.libraries.sort();
    built.libraries.dedup();
    built.foreign.sort();
    built.foreign.dedup();
    built
}

impl Built {
    fn add_libraries(&mut self, root: &Path, artifact: &Value) {
        let own = artifact["manifest_path"]
            .as_str()
            .is_some_and(|manifest| Path::new(manifest).starts_with(root));
        let libraries = artifact["filenames"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(Path::new)
            .filter(|file| {
                file.extension()
                    .is_some_and(|extension| extension == "rlib")
            });
        for library in libraries {
            if own {
                self.libraries.push(library.to_path_buf());
            } else if let Some(name) = library.file_name() {
                self.foreign.push(name.to_string_lossy().into_owned());
            }
        }
    }
}

fn test_binary(artifact: &Value) -> Option<TestBinary> {
    let executable = PathBuf::from(artifact["executable"].as_str()?);
    let directory = Path::new(artifact["manifest_path"].as_str()?).parent()?;
    let folder = directory.file_name()?.to_str()?;
    let target = artifact["target"]["name"].as_str()?;
    Some(TestBinary {
        name: format!("{folder}::{target}"),
        crate_name: target.replace('-', "_"),
        executable,
        directory: directory.to_path_buf(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const MESSAGES: &str = r#"note: une ligne de texte
{"reason":"compiler-artifact","manifest_path":"/w/crates/sf-game/Cargo.toml","target":{"name":"mapgen"},"profile":{"test":true},"executable":"/w/target/debug/deps/mapgen-1"}
{"reason":"compiler-artifact","manifest_path":"/w/crates/sf-signal/Cargo.toml","target":{"name":"sf-signal"},"profile":{"test":true},"executable":"/w/target/debug/deps/sf_signal-1"}
{"reason":"compiler-artifact","manifest_path":"/w/crates/sf-core/Cargo.toml","target":{"name":"sf_core"},"profile":{"test":false},"filenames":["/w/out/libsf_core-2.rlib","/w/out/libsf_core-2.rmeta"],"executable":null}
{"reason":"compiler-artifact","manifest_path":"/w/crates/sf-core/Cargo.toml","target":{"name":"sf_core"},"profile":{"test":false},"filenames":["/w/out/libsf_core-2.rlib"],"executable":null}
{"reason":"compiler-artifact","manifest_path":"/home/x/.cargo/serde/Cargo.toml","target":{"name":"serde"},"profile":{"test":false},"filenames":["/w/out/libserde-3.rlib"],"executable":null}
{"reason":"compiler-artifact","manifest_path":"/home/x/.cargo/libc/Cargo.toml","target":{"name":"libc"},"profile":{"test":false},"filenames":["/w/out/liblibc-4.rlib"],"executable":null}
{"reason":"compiler-artifact","manifest_path":"/w/crates/sf-core/Cargo.toml","target":{"name":"sf_core"},"profile":{"test":true},"executable":null}
{"reason":"build-finished","success":true}"#;

    #[test]
    fn test_executables_repository_libraries_and_foreign_ones_are_told_apart() {
        let built = parse_artifacts(Path::new("/w"), MESSAGES);
        let names: Vec<(&str, &str)> = built
            .binaries
            .iter()
            .map(|binary| (binary.name.as_str(), binary.crate_name.as_str()))
            .collect();
        assert_eq!(
            names,
            [
                ("sf-game::mapgen", "mapgen"),
                ("sf-signal::sf-signal", "sf_signal")
            ]
        );
        assert_eq!(built.binaries[0].directory, Path::new("/w/crates/sf-game"));
        assert_eq!(built.libraries, [PathBuf::from("/w/out/libsf_core-2.rlib")]);
        assert_eq!(built.foreign, ["liblibc-4.rlib", "libserde-3.rlib"]);
    }
}
