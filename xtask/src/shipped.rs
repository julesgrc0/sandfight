use std::path::Path;

use anyhow::{Context, Result, bail};

const DEV_MARKS: [(&str, &str); 8] = [
    ("Sprites et animations", "crates/sf-app/src/screens.rs"),
    ("Terrain d'essai", "crates/sf-app/src/screens.rs"),
    ("Salon simulé", "crates/sf-app/src/screens.rs"),
    (
        "Modifications non enregistrées",
        "crates/sf-app/src/dev/sprite_view.rs",
    ),
    ("Fête nationale", "crates/sf-app/src/dev/playground.rs"),
    ("simulation.tick", "crates/sf-profile/src/catalogue.rs"),
    ("sandfight-profil", "crates/sf-profile/src/recording.rs"),
    ("sf_profile_save", "crates/sf-app/js/sf_net.js"),
];

fn refuse(name: &str, contents: &[u8]) -> Result<()> {
    let text = String::from_utf8_lossy(contents);
    let found: Vec<String> = DEV_MARKS
        .iter()
        .filter(|(mark, _)| text.contains(mark))
        .map(|(mark, source)| format!("{mark} ({source})"))
        .collect();
    if !found.is_empty() {
        bail!(
            "{name} contient des outils de développement : {}",
            found.join(", ")
        );
    }
    Ok(())
}

pub fn refuse_dev_tools(path: &Path) -> Result<()> {
    let contents = std::fs::read(path).with_context(|| format!("lecture de {}", path.display()))?;
    refuse(&path.display().to_string(), &contents)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::run::workspace_root;

    #[test]
    fn a_clean_build_is_accepted() {
        assert!(refuse("sandfight", b"rien").is_ok());
    }

    #[test]
    fn a_forgotten_tool_is_named_with_its_source() {
        let contents = "\0Terrain d'essai\0simulation.tick\0".as_bytes();
        let error = refuse("sandfight", contents).unwrap_err();
        assert_eq!(
            error.to_string(),
            "sandfight contient des outils de développement : Terrain d'essai (crates/sf-app/src/screens.rs), simulation.tick (crates/sf-profile/src/catalogue.rs)"
        );
    }

    #[test]
    fn every_mark_is_still_written_in_its_source() {
        for (mark, source) in DEV_MARKS {
            let text = std::fs::read_to_string(workspace_root().join(source)).expect(source);
            assert!(text.contains(mark), "{source} no longer contains {mark}");
        }
    }
}
