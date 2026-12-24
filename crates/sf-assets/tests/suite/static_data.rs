use std::fs;
use std::path::{Path, PathBuf};

fn files_under(root: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(root).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files_under(&path, found);
        } else {
            found.push(path);
        }
    }
}

fn relative(path: &Path, root: &Path) -> String {
    path.strip_prefix(root)
        .unwrap()
        .to_string_lossy()
        .replace('\\', "/")
}

#[test]
fn every_data_file_is_compiled_in() {
    let root = &PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let mut data = Vec::new();
    files_under(&root.join("data"), &mut data);
    let mut sources = Vec::new();
    files_under(&root.join("src"), &mut sources);
    let embedded: Vec<String> = sources
        .iter()
        .map(|path| fs::read_to_string(path).unwrap())
        .flat_map(|text| text.lines().map(str::to_string).collect::<Vec<_>>())
        .collect();
    assert!(!data.is_empty());
    for file in data {
        let name = relative(&file, root);
        let referenced = embedded.iter().enumerate().any(|(index, line)| {
            line.contains(&format!("{name}\"")) && {
                let window = &embedded[index.saturating_sub(1)..=index];
                window
                    .iter()
                    .any(|text| text.contains("include_str!") || text.contains("include_bytes!"))
            }
        });
        assert!(referenced, "{name} is not compiled into the binary");
    }
}
