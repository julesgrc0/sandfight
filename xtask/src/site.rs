use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};

use crate::run::{run_step, workspace_root};
use crate::web;

const INSTALL_ORDER: [&str; 2] = ["sandfight.wasm", "sandfight.js"];

pub fn site_dir() -> PathBuf {
    workspace_root().join("web")
}

pub fn ensure_site(dir: &Path) -> Result<()> {
    if !dir.join("package.json").is_file() {
        bail!(
            "site introuvable : {} n'existe pas (le projet SvelteKit doit être présent dans web/)",
            dir.join("package.json").display()
        );
    }
    Ok(())
}

pub fn game_dir(site: &Path) -> PathBuf {
    site.join("static").join("game")
}

pub fn ensure_bun() -> Result<()> {
    let ready = Command::new("bun")
        .arg("--version")
        .output()
        .is_ok_and(|out| out.status.success());
    if !ready {
        bail!("bun introuvable : installez-le depuis https://bun.sh");
    }
    Ok(())
}

fn bun(args: &[&str], dir: &Path, label: &str) -> Result<()> {
    run_step(Command::new("bun").args(args).current_dir(dir), label)
}

pub fn install_game(dist: &Path, site: &Path) -> Result<()> {
    let game = game_dir(site);
    std::fs::create_dir_all(&game).with_context(|| format!("création de {}", game.display()))?;
    for name in INSTALL_ORDER {
        std::fs::copy(dist.join(name), game.join(name))
            .with_context(|| format!("copie de {name} vers {}", game.display()))?;
    }
    Ok(())
}

pub fn build(release: bool) -> Result<()> {
    let site = site_dir();
    ensure_site(&site)?;
    ensure_bun()?;
    let dist = web::build(release)?;
    install_game(&dist, &site)?;
    bun(&["install"], &site, "bun install")?;
    bun(&["run", "build"], &site, "bun run build")?;
    println!("site : {}", site.join("build").display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_site_is_reported_clearly() {
        let error = ensure_site(Path::new("/nonexistent/site")).unwrap_err();
        assert!(error.to_string().contains("site introuvable"));
    }

    #[test]
    fn existing_site_is_accepted() {
        let dir = std::env::temp_dir().join(format!("sf-xtask-site-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("package.json"), "{}").unwrap();
        assert!(ensure_site(&dir).is_ok());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn every_built_file_is_installed() {
        let mut installed = INSTALL_ORDER;
        installed.sort_unstable();
        assert_eq!(installed, web::DIST_FILES);
    }

    #[test]
    fn game_files_land_in_static_game() {
        assert!(game_dir(Path::new("web")).ends_with("static/game"));
    }
}
