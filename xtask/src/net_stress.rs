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
        .args(options)
        .args(["--out", OUT]);
    command
}

pub fn run(options: &[String]) -> Result<()> {
    run_step(&mut command(options), "net-stress")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_reach_the_example_before_the_output_folder() {
        let command = command(&["--real".to_string()]);
        let args: Vec<_> = command
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            args.join(" "),
            "run --release -p sf-session --features sf-profile/profile --example net_stress -- --real --out target/profils"
        );
    }
}
