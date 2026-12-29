use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};

use crate::pipeline;
use crate::state::Request;

pub const FORMAT: [&str; 4] = ["fmt", "--all", "--", "--check"];

pub const TEST_BUILD: [&str; 4] = ["test", "--workspace", "--tests", "--no-run"];

pub const CLIPPY: [&str; 6] = [
    "clippy",
    "--workspace",
    "--all-targets",
    "--",
    "-D",
    "warnings",
];

pub const SITE_STEPS: [(&str, &[&str]); 2] = [
    ("site install", &["install", "--frozen-lockfile"]),
    ("site verify", &["run", "verify"]),
];

pub const PACKAGE_VARIABLES: [&str; 17] = [
    "CARGO_MANIFEST_DIR",
    "CARGO_MANIFEST_LINKS",
    "CARGO_MANIFEST_PATH",
    "CARGO_PKG_AUTHORS",
    "CARGO_PKG_DESCRIPTION",
    "CARGO_PKG_HOMEPAGE",
    "CARGO_PKG_LICENSE",
    "CARGO_PKG_LICENSE_FILE",
    "CARGO_PKG_NAME",
    "CARGO_PKG_README",
    "CARGO_PKG_REPOSITORY",
    "CARGO_PKG_RUST_VERSION",
    "CARGO_PKG_VERSION",
    "CARGO_PKG_VERSION_MAJOR",
    "CARGO_PKG_VERSION_MINOR",
    "CARGO_PKG_VERSION_PATCH",
    "CARGO_PKG_VERSION_PRE",
];

pub fn format_args(terminal: bool) -> Vec<&'static str> {
    let mut args = FORMAT.to_vec();
    if !terminal {
        args.extend(["--color", "never"]);
    }
    args
}

fn enclosing_workspace(start: &Path) -> PathBuf {
    start
        .ancestors()
        .find(|folder| {
            folder
                .join("tools")
                .join("xtask")
                .join("Cargo.toml")
                .is_file()
        })
        .unwrap_or(start)
        .to_path_buf()
}

pub fn workspace_root() -> PathBuf {
    let start = std::env::var_os("CARGO_MANIFEST_DIR")
        .map(PathBuf::from)
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_default();
    enclosing_workspace(&start)
}

pub fn cargo() -> Command {
    let program = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let mut command = Command::new(program);
    command.current_dir(workspace_root());
    for name in PACKAGE_VARIABLES {
        command.env_remove(name);
    }
    command
}

pub fn responds(program: &str, argument: &str) -> bool {
    Command::new(program)
        .arg(argument)
        .output()
        .is_ok_and(|output| output.status.success())
}

pub fn bun() -> Result<Command> {
    if !responds("bun", "--version") {
        bail!("bun est introuvable : installez-le (https://bun.sh) pour vérifier le site");
    }
    let mut command = Command::new("bun");
    command.current_dir(workspace_root().join("web"));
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
    pipeline::command(Request::Ci, true)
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
    fn ci_covers_format_clippy_and_the_site() {
        assert_eq!(FORMAT, ["fmt", "--all", "--", "--check"]);
        assert_eq!(
            CLIPPY,
            [
                "clippy",
                "--workspace",
                "--all-targets",
                "--",
                "-D",
                "warnings"
            ]
        );
        let site: Vec<&str> = SITE_STEPS.iter().map(|(label, _)| *label).collect();
        assert_eq!(site, ["site install", "site verify"]);
        assert_eq!(SITE_STEPS[0].1, ["install", "--frozen-lockfile"]);
        assert_eq!(SITE_STEPS[1].1, ["run", "verify"]);
    }

    #[test]
    fn the_test_build_leaves_out_examples_and_binaries_without_tests() {
        assert_eq!(TEST_BUILD, ["test", "--workspace", "--tests", "--no-run"]);
    }

    #[test]
    fn redirected_format_output_has_no_color() {
        assert_eq!(format_args(true), ["fmt", "--all", "--", "--check"]);
        assert_eq!(
            format_args(false),
            ["fmt", "--all", "--", "--check", "--color", "never"]
        );
    }

    #[test]
    fn nested_cargo_forgets_the_package_of_xtask() {
        let command = cargo();
        for name in [
            "CARGO_MANIFEST_DIR",
            "CARGO_PKG_NAME",
            "CARGO_PKG_VERSION_PATCH",
        ] {
            assert!(
                command
                    .get_envs()
                    .any(|(key, value)| key == name && value.is_none()),
                "{name}"
            );
        }
    }

    #[test]
    fn the_root_is_the_closest_folder_that_holds_xtask() {
        let tree = crate::test_dir("xtask-root");
        let slot = tree.join(".worktrees").join("slot-1");
        let sources = tree.join("crates").join("x").join("src");
        for folder in [
            tree.join("tools").join("xtask"),
            slot.join("tools").join("xtask"),
            slot.join("crates"),
            sources.clone(),
        ] {
            std::fs::create_dir_all(folder).unwrap();
        }
        std::fs::write(tree.join("tools").join("xtask").join("Cargo.toml"), "").unwrap();
        std::fs::write(slot.join("tools").join("xtask").join("Cargo.toml"), "").unwrap();
        assert_eq!(enclosing_workspace(&tree.join("tools").join("xtask")), tree);
        assert_eq!(enclosing_workspace(&sources), tree);
        assert_eq!(enclosing_workspace(&slot.join("crates")), slot);
        assert_eq!(enclosing_workspace(&slot), slot);
        std::fs::remove_dir_all(&tree).unwrap();
        assert_eq!(enclosing_workspace(&sources), sources);
    }

    #[test]
    fn workspace_root_holds_the_crates() {
        assert!(workspace_root().join("Cargo.toml").is_file());
        assert!(workspace_root().join("crates").join("sf-app").is_dir());
    }
}
