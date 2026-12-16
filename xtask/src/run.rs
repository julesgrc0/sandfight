use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};

pub const CI_STEPS: [(&str, &[&str]); 4] = [
    ("format", &["fmt", "--all", "--", "--check"]),
    (
        "clippy",
        &[
            "clippy",
            "--workspace",
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ],
    ),
    ("tests", &["test", "--workspace"]),
    ("build sf-app", &["build", "-p", "sf-app"]),
];

pub const SITE_STEPS: [(&str, &[&str]); 2] = [
    ("site install", &["install", "--frozen-lockfile"]),
    ("site verify", &["run", "verify"]),
];

pub fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask est dans le workspace")
        .to_path_buf()
}

pub fn cargo() -> Command {
    let program = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let mut command = Command::new(program);
    command.current_dir(workspace_root());
    command
}

pub fn bun() -> Result<Command> {
    let available = Command::new("bun")
        .arg("--version")
        .output()
        .is_ok_and(|output| output.status.success());
    if !available {
        bail!("bun est introuvable : installez-le (https://bun.sh) pour vérifier le site");
    }
    let mut command = Command::new("bun");
    command.current_dir(workspace_root().join("site"));
    Ok(command)
}

pub fn run_step(command: &mut Command, label: &str) -> Result<()> {
    println!("==> {label}");
    let status = command
        .status()
        .with_context(|| format!("impossible de lancer : {label}"))?;
    if !status.success() {
        bail!("échec : {label} ({status})");
    }
    Ok(())
}

pub fn ci() -> Result<()> {
    for (label, args) in CI_STEPS {
        run_step(cargo().args(args), label)?;
    }
    for (label, args) in SITE_STEPS {
        run_step(bun()?.args(args), label)?;
    }
    println!("CI locale : tout est vert");
    Ok(())
}

pub fn sheets() -> Result<()> {
    let out = workspace_root().join("target").join("sheets");
    run_step(
        cargo()
            .args(["run", "-p", "sf-assets", "--example", "contact_sheet", "--"])
            .arg(&out),
        "planches de contact",
    )?;
    run_step(
        cargo()
            .args(["run", "-p", "sf-app", "--example", "season_swatches", "--"])
            .arg(&out),
        "planche des saisons",
    )?;
    println!("planches : {}", out.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ci_steps_run_in_order() {
        let labels: Vec<&str> = CI_STEPS.iter().map(|(label, _)| *label).collect();
        assert_eq!(labels, ["format", "clippy", "tests", "build sf-app"]);
        let site_labels: Vec<&str> = SITE_STEPS.iter().map(|(label, _)| *label).collect();
        assert_eq!(site_labels, ["site install", "site verify"]);
        assert_eq!(SITE_STEPS[0].1, ["install", "--frozen-lockfile"]);
        assert_eq!(SITE_STEPS[1].1, ["run", "verify"]);
        assert_eq!(CI_STEPS[0].1, ["fmt", "--all", "--", "--check"]);
        assert_eq!(
            CI_STEPS[1].1,
            [
                "clippy",
                "--workspace",
                "--all-targets",
                "--",
                "-D",
                "warnings"
            ]
        );
    }

    #[test]
    fn workspace_root_holds_the_crates() {
        assert!(workspace_root().join("Cargo.toml").is_file());
        assert!(workspace_root().join("crates").join("sf-app").is_dir());
    }
}
