use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

const SKIPPED: [&str; 2] = ["target", "node_modules"];
const WORKSPACE_FILES: [&str; 4] = [
    "Cargo.toml",
    "Cargo.lock",
    "rust-toolchain.toml",
    ".cargo/config.toml",
];
const WORKSPACE_FOLDER: &str = "docs";

pub type Contents = Vec<(PathBuf, Vec<u8>)>;

pub fn files(root: &Path, directory: &Path) -> Result<Contents> {
    let mut found = read_all(directory, collect(directory)?)?;
    if directory == root.join("tools/xtask") {
        let mut shared: Vec<PathBuf> = WORKSPACE_FILES
            .iter()
            .map(|file| root.join(file))
            .filter(|path| path.is_file())
            .collect();
        let folder = root.join(WORKSPACE_FOLDER);
        if folder.is_dir() {
            shared.extend(collect(&folder)?);
        }
        found.extend(read_all(root, shared)?);
    }
    Ok(found)
}

pub fn regressions(directory: &Path) -> Result<Contents> {
    let paths = collect(directory)?
        .into_iter()
        .filter(|path| {
            path.strip_prefix(directory)
                .unwrap_or(path)
                .to_string_lossy()
                .contains("proptest-regressions")
        })
        .collect();
    read_all(directory, paths)
}

fn collect(directory: &Path) -> Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    let mut folders = vec![directory.to_path_buf()];
    while let Some(folder) = folders.pop() {
        let entries =
            fs::read_dir(&folder).with_context(|| format!("lecture de {}", folder.display()))?;
        for entry in entries {
            let entry = entry?;
            let path = entry.path();
            if !path.is_dir() {
                found.push(path);
            } else if !SKIPPED.iter().any(|name| entry.file_name() == *name) {
                folders.push(path);
            }
        }
    }
    found.sort();
    Ok(found)
}

fn read_all(base: &Path, paths: Vec<PathBuf>) -> Result<Contents> {
    paths
        .into_iter()
        .map(|path| {
            let content =
                fs::read(&path).with_context(|| format!("lecture de {}", path.display()))?;
            let relative = path.strip_prefix(base).unwrap_or(&path).to_path_buf();
            Ok((relative, content))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(root: &Path, path: &str) {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "x").unwrap();
    }

    fn names(found: Contents) -> Vec<String> {
        found
            .iter()
            .map(|(path, _)| path.to_string_lossy().replace('\\', "/"))
            .collect()
    }

    #[test]
    fn built_folders_are_skipped_and_xtask_also_reads_the_workspace() {
        let root = std::env::temp_dir().join(format!("xtask-scope-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        for path in [
            "Cargo.toml",
            "Cargo.lock",
            "docs/PERF.md",
            "tools/xtask/src/main.rs",
            "tools/xtask/target/built",
            "tools/xtask/node_modules/module",
            "tools/xtask/proptest-regressions/a.txt",
        ] {
            write(&root, path);
        }
        let xtask = root.join("tools/xtask");
        assert_eq!(
            names(files(&root, &xtask).unwrap()),
            [
                "proptest-regressions/a.txt",
                "src/main.rs",
                "Cargo.toml",
                "Cargo.lock",
                "docs/PERF.md"
            ]
        );
        assert_eq!(
            names(regressions(&xtask).unwrap()),
            ["proptest-regressions/a.txt"]
        );
        assert_eq!(
            names(files(&root, &root.join("docs")).unwrap()),
            ["PERF.md"]
        );
        fs::remove_dir_all(&root).unwrap();
    }
}
