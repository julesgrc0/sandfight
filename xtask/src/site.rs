use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};

use crate::run::{run_step, workspace_root};
use crate::web::{self, DIST_FILES};

pub fn site_dir() -> PathBuf {
    workspace_root().join("site")
}

pub fn ensure_site(dir: &Path) -> Result<()> {
    if !dir.join("package.json").is_file() {
        bail!(
            "site introuvable : {} n'existe pas (le projet SvelteKit doit être présent dans site/)",
            dir.join("package.json").display()
        );
    }
    Ok(())
}

pub fn game_dir(site: &Path) -> PathBuf {
    site.join("static").join("game")
}

fn ensure_bun() -> Result<()> {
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

pub fn build(release: bool) -> Result<()> {
    let site = site_dir();
    ensure_site(&site)?;
    ensure_bun()?;
    web::build(release)?;
    let dist = workspace_root().join("target").join("web-dist");
    let game = game_dir(&site);
    std::fs::create_dir_all(&game).with_context(|| format!("création de {}", game.display()))?;
    for name in DIST_FILES {
        std::fs::copy(dist.join(name), game.join(name))
            .with_context(|| format!("copie de {name} vers {}", game.display()))?;
    }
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
        let dir = std::env::temp_dir().join("sf-xtask-site-test");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("package.json"), "{}").unwrap();
        assert!(ensure_site(&dir).is_ok());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn game_files_land_in_static_game() {
        assert!(game_dir(Path::new("site")).ends_with("static/game"));
    }
}
