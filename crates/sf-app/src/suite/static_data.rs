use std::fs;
use std::path::{Path, PathBuf};

const EXEMPT_FILES: [&str; 4] = ["settings.rs", "deeplink.rs", "bench_run.rs", "profile.rs"];
const FORBIDDEN: [&str; 9] = [
    "fs::read(",
    "fs::read_to_string(",
    "fs::write(",
    "File::open(",
    "File::create(",
    "load_texture(",
    "load_image(",
    "LoadTexture",
    "LoadImage",
];

fn sources_under(root: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(root).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            if path
                .file_name()
                .is_some_and(|name| name == "dev" || name == "suite")
            {
                continue;
            }
            sources_under(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(path);
        }
    }
}

#[test]
fn no_runtime_data_reads_outside_dev() {
    let root = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("src");
    let mut sources = Vec::new();
    sources_under(&root, &mut sources);
    assert!(sources.len() > 20);
    let mut offences = Vec::new();
    for path in sources {
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        if EXEMPT_FILES.contains(&name.as_str()) {
            continue;
        }
        let text = fs::read_to_string(&path).unwrap();
        for (index, line) in text.lines().enumerate() {
            if FORBIDDEN.iter().any(|pattern| line.contains(pattern)) {
                offences.push(format!("{name}:{}: {}", index + 1, line.trim()));
            }
        }
    }
    assert!(offences.is_empty(), "{offences:#?}");
}
