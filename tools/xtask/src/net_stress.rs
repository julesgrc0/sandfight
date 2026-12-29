use std::process::Command;

use anyhow::Result;

use crate::run::{cargo, run_step};

const OUT: &str = "target/profils";

fn command(options: &[String]) -> Command {
    let mut command = cargo();
    command
        .args(["run", "--release", "-p", "sf-session"])
        .args(["--features", "sf-profile/profile"])
        .args(["--example", "net_stress", "--"])
        .args(["--out", OUT])
        .args(options);
    command
}

pub fn run(options: &[String]) -> Result<()> {
    run_step(&mut command(options), "net-stress")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chosen_output_folder_wins_over_the_default() {
        let command = command(&["--out".to_string(), "ailleurs".to_string()]);
        let args: Vec<_> = command
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            args.join(" "),
            "run --release -p sf-session --features sf-profile/profile --example net_stress -- --out target/profils --out ailleurs"
        );
    }
}
