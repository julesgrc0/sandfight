use std::process::Command;

use anyhow::{Context, Result};

use crate::run::run_step;
use crate::site;

const CALLER_FOLDER: &str = "SHOTS_FROM";

fn script(options: &[String]) -> Command {
    let mut command = Command::new("bun");
    command
        .args(["run", "shots"])
        .args(options)
        .current_dir(site::site_dir());
    command
}

pub fn run(options: &[String], build: bool) -> Result<()> {
    if build {
        site::build(false)?;
    } else {
        site::ensure_bun()?;
    }
    let caller = std::env::current_dir().context("dossier courant illisible")?;
    run_step(script(options).env(CALLER_FOLDER, caller), "bun run shots")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_options_reach_the_site_script() {
        let command = script(&["rocket".to_string(), "--count".to_string()]);
        let args: Vec<_> = command.get_args().collect();
        assert_eq!(args, ["run", "shots", "rocket", "--count"]);
        assert_eq!(command.get_current_dir(), Some(site::site_dir().as_path()));
    }
}
