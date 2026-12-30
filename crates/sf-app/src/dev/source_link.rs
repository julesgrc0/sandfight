use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

use sf_game::SourceRef;

const DATA_DIR: &str = "crates/sf-game/data";
const SOURCE_DIR: &str = "crates/sf-game/src";
const EDITOR_VARIABLE: &str = "SANDFIGHT_EDITOR";

#[derive(Debug, PartialEq, Eq)]
struct Invocation {
    program: OsString,
    args: Vec<OsString>,
}

impl Invocation {
    fn new<const N: usize>(program: &str, args: [OsString; N]) -> Invocation {
        Invocation {
            program: program.into(),
            args: args.into(),
        }
    }
}

pub fn repository_root(assets: &Path) -> Option<PathBuf> {
    let root = assets.ancestors().nth(2)?;
    root.join(DATA_DIR).is_dir().then(|| root.to_path_buf())
}

pub fn locate(root: &Path, source: SourceRef) -> Option<(PathBuf, usize)> {
    let path = root.join(SOURCE_DIR).join(source.file);
    let text = std::fs::read_to_string(&path).ok()?;
    let index = text.lines().position(|line| defines(line, source.item))?;
    Some((path, index + 1))
}

fn defines(line: &str, item: &str) -> bool {
    line.match_indices(item).any(|(start, found)| {
        !line[start + found.len()..].starts_with(|next: char| next.is_alphanumeric() || next == '_')
    })
}

fn system_opener() -> Option<&'static str> {
    if cfg!(target_os = "macos") {
        Some("open")
    } else if cfg!(target_os = "linux") {
        Some("xdg-open")
    } else {
        None
    }
}

fn invocations(
    editor: Option<&str>,
    opener: Option<&str>,
    path: &Path,
    line: usize,
) -> Vec<Invocation> {
    let mut position = path.as_os_str().to_os_string();
    position.push(format!(":{line}"));
    let chosen = editor
        .filter(|program| !program.is_empty())
        .map(|program| Invocation::new(program, [position.clone()]));
    let code = Invocation::new("code", ["-g".into(), position]);
    let system = opener.map(|program| Invocation::new(program, [path.into()]));
    chosen.into_iter().chain([code]).chain(system).collect()
}

fn open_with(
    invocations: &[Invocation],
    path: &Path,
    line: usize,
    launch: impl FnMut(&Invocation) -> bool,
) -> Result<(), String> {
    if invocations.iter().any(launch) {
        Ok(())
    } else {
        Err(format!("Éditeur introuvable : {}:{line}", path.display()))
    }
}

fn launch(invocation: &Invocation) -> bool {
    let Ok(mut child) = Command::new(&invocation.program)
        .args(&invocation.args)
        .spawn()
    else {
        return false;
    };
    let _ = std::thread::Builder::new().spawn(move || child.wait());
    true
}

pub fn open(path: &Path, line: usize) -> Result<(), String> {
    let editor = std::env::var(EDITOR_VARIABLE).ok();
    let list = invocations(editor.as_deref(), system_opener(), path, line);
    open_with(&list, path, line, launch)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sf_game::CodeStep;

    fn repository() -> PathBuf {
        repository_root(&sf_assets::source_dir()).unwrap()
    }

    #[test]
    fn every_code_block_finds_its_source() {
        let root = repository();
        for step in CodeStep::ALL {
            let source = step.source();
            let (path, line) = locate(&root, source).unwrap_or_else(|| panic!("{step:?}"));
            let text = std::fs::read_to_string(path).unwrap();
            assert!(
                text.lines().nth(line - 1).unwrap().contains(source.item),
                "{step:?}"
            );
        }
    }

    #[test]
    fn a_longer_name_is_not_the_item() {
        assert!(!defines("    fn choose_weapon(&self) {", "fn choose"));
        assert!(defines("    fn choose(&self) {", "fn choose"));
        assert!(defines("pub fn choose<T>(value: T) {", "fn choose"));
    }

    #[test]
    fn there_is_no_repository_above_a_stranger_folder() {
        assert_eq!(repository_root(&std::env::temp_dir().join("a/b")), None);
    }

    fn words(invocation: &Invocation) -> Vec<String> {
        std::iter::once(&invocation.program)
            .chain(&invocation.args)
            .map(|word| word.to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn editors_are_tried_in_order_with_separate_arguments() {
        let path = Path::new("/un dossier/bot.rs");
        let tried: Vec<Vec<String>> = invocations(Some("mon éditeur"), Some("open"), path, 12)
            .iter()
            .map(words)
            .collect();
        assert_eq!(
            tried,
            vec![
                vec!["mon éditeur", "/un dossier/bot.rs:12"],
                vec!["code", "-g", "/un dossier/bot.rs:12"],
                vec!["open", "/un dossier/bot.rs"],
            ]
        );
        assert_eq!(invocations(None, None, path, 12).len(), 1);
        assert_eq!(invocations(Some(""), None, path, 12).len(), 1);
    }

    #[test]
    fn the_first_editor_that_starts_wins_and_none_is_reported() {
        let path = Path::new("bot.rs");
        let list = invocations(Some("absent"), Some("open"), path, 3);
        let mut asked = Vec::new();
        let opened = open_with(&list, path, 3, |invocation| {
            asked.push(words(invocation)[0].clone());
            invocation.program == "code"
        });
        assert_eq!(opened, Ok(()));
        assert_eq!(asked, ["absent", "code"]);
        assert_eq!(
            open_with(&list, path, 3, |_| false),
            Err("Éditeur introuvable : bot.rs:3".to_string())
        );
    }
}
