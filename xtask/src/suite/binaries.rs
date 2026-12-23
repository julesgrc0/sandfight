use std::path::{Path, PathBuf};

use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TestBinary {
    pub name: String,
    pub executable: PathBuf,
    pub directory: PathBuf,
}

pub fn parse_artifacts(messages: &str) -> Vec<TestBinary> {
    messages
        .lines()
        .filter(|line| line.starts_with('{'))
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter_map(|message| test_binary(&message))
        .collect()
}

fn test_binary(message: &Value) -> Option<TestBinary> {
    if message["reason"] != "compiler-artifact" || message["profile"]["test"] != true {
        return None;
    }
    let executable = PathBuf::from(message["executable"].as_str()?);
    let directory = Path::new(message["manifest_path"].as_str()?).parent()?;
    let folder = directory.file_name()?.to_str()?;
    let target = message["target"]["name"].as_str()?;
    Some(TestBinary {
        name: format!("{folder}::{target}"),
        executable,
        directory: directory.to_path_buf(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_test_executables_are_kept() {
        let messages = r#"note: une ligne de texte
{"reason":"compiler-artifact","manifest_path":"/w/crates/sf-game/Cargo.toml","target":{"name":"mapgen"},"profile":{"test":true},"executable":"/w/target/debug/deps/mapgen-1"}
{"reason":"compiler-artifact","manifest_path":"/w/crates/sf-app/Cargo.toml","target":{"name":"sandfight"},"profile":{"test":false},"executable":"/w/target/debug/sandfight"}
{"reason":"compiler-artifact","manifest_path":"/w/crates/sf-core/Cargo.toml","target":{"name":"sf_core"},"profile":{"test":true},"executable":null}
{"reason":"build-finished","success":true}"#;
        let binaries = parse_artifacts(messages);
        assert_eq!(binaries.len(), 1);
        assert_eq!(binaries[0].name, "sf-game::mapgen");
        assert_eq!(binaries[0].directory, PathBuf::from("/w/crates/sf-game"));
    }
}
