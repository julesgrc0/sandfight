use std::path::Path;

use anyhow::{Context, Result, bail};

const DEV_MARKS: [(&str, &str); 14] = [
    ("Sprites et animations", "crates/sf-app/src/screens.rs"),
    ("Terrain d'essai", "crates/sf-app/src/screens.rs"),
    ("Salon simulé", "crates/sf-app/src/screens.rs"),
    ("Intelligence des bots", "crates/sf-app/src/screens.rs"),
    (
        "Modifications non enregistrées",
        "crates/sf-app/src/dev/sprite_view/mod.rs",
    ),
    ("vitrine", "crates/sf-app/src/showcase_scene.rs"),
    ("niveau : nom inconnu", "crates/sf-app/src/level_scene.rs"),
    ("sandfightScene", "crates/sf-app/js/sf_net.js"),
    ("Cerveaux identiques", "crates/sf-app/src/dev/brain_duel.rs"),
    ("Fête nationale", "crates/sf-app/src/dev/playground.rs"),
    ("simulation.tick", "crates/sf-profile/src/catalogue.rs"),
    ("image.reaction", "crates/sf-profile/src/catalogue.rs"),
    ("sandfight-profil", "crates/sf-profile/src/recording.rs"),
    ("application/octet-stream", "crates/sf-app/js/sf_net.js"),
];

const PAGE_BRIDGE: [&str; 5] = [
    "sandfightText",
    "sandfightSafeArea",
    "sandfightHardware",
    "sandfightLanguage",
    "sandfightLoadLanguage",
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

fn missing_bridge(name: &str, contents: &[u8]) -> Result<()> {
    let text = String::from_utf8_lossy(contents);
    let missing: Vec<&str> = PAGE_BRIDGE
        .into_iter()
        .filter(|shared| !text.contains(shared))
        .collect();
    if !missing.is_empty() {
        bail!(
            "{name} a perdu des noms partagés avec la page : {}",
            missing.join(", ")
        );
    }
    Ok(())
}

pub fn require_page_bridge(path: &Path) -> Result<()> {
    let contents = std::fs::read(path).with_context(|| format!("lecture de {}", path.display()))?;
    missing_bridge(&path.display().to_string(), &contents)
}

pub fn refuse_local_paths(path: &Path) -> Result<()> {
    let Some(home) = crate::web::home_dir() else {
        return Ok(());
    };
    let contents = std::fs::read(path).with_context(|| format!("lecture de {}", path.display()))?;
    leaked_home(
        &path.display().to_string(),
        &contents,
        &home.display().to_string(),
    )
}

fn leaked_home(name: &str, contents: &[u8], home: &str) -> Result<()> {
    let text = String::from_utf8_lossy(contents);
    if !home.is_empty() && text.contains(home) {
        bail!("{name} contient le dossier personnel {home}");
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

    #[test]
    fn no_language_file_ships_a_development_text() {
        let folder = workspace_root().join(crate::web::LANGUAGE_SOURCES);
        let mut checked = 0;
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path
                .extension()
                .is_some_and(|extension| extension == "lang")
            {
                let contents = std::fs::read(&path).unwrap();
                let result = refuse(&path.display().to_string(), &contents);
                assert!(result.is_ok(), "{result:?}");
                checked += 1;
            }
        }
        assert_eq!(checked, 5);
    }

    #[test]
    fn a_build_without_the_home_folder_is_accepted() {
        assert!(leaked_home("sandfight.wasm", b"/cargo/registry/src/x", "/home/u").is_ok());
    }

    #[test]
    fn a_home_folder_in_the_bundle_is_refused() {
        let error =
            leaked_home("sandfight.wasm", b"\0/home/u/.cargo/registry\0", "/home/u").unwrap_err();
        assert_eq!(
            error.to_string(),
            "sandfight.wasm contient le dossier personnel /home/u"
        );
    }

    #[test]
    fn a_page_bridge_with_every_shared_name_is_accepted() {
        let contents = "window.sandfightText.show();window.sandfightSafeArea();window.sandfightHardware.keyboard;window.sandfightLanguage;window.sandfightLoadLanguage()";
        assert!(missing_bridge("sandfight.js", contents.as_bytes()).is_ok());
    }

    #[test]
    fn a_renamed_bridge_name_is_refused_by_name() {
        for name in PAGE_BRIDGE {
            let contents: String = PAGE_BRIDGE
                .iter()
                .filter(|other| **other != name)
                .map(|other| format!("window.{other};"))
                .collect();
            let error = missing_bridge("sandfight.js", contents.as_bytes()).unwrap_err();
            assert_eq!(
                error.to_string(),
                format!("sandfight.js a perdu des noms partagés avec la page : {name}")
            );
        }
    }
}
