use anyhow::{Result, bail};

pub const USAGE: &str = "usage : cargo xtask <ci | test [--quick] [--no-cache] | slot <open <branche> [base] | close <branche> | list | refresh> | web [--release] | sheets | package | site [--release]>";

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Ci,
    Test { quick: bool, cached: bool },
    Slot(SlotCommand),
    Web { release: bool },
    Sheets,
    Package,
    Site { release: bool },
}

#[derive(Debug, PartialEq, Eq)]
pub enum SlotCommand {
    Open { branch: String, base: String },
    Close { branch: String },
    List,
    Refresh,
}

pub fn parse(args: &[String]) -> Result<Command> {
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words.as_slice() {
        ["ci"] => Ok(Command::Ci),
        ["test"] => Ok(Command::Test {
            quick: false,
            cached: true,
        }),
        ["test", "--quick"] => Ok(Command::Test {
            quick: true,
            cached: true,
        }),
        ["test", "--no-cache"] => Ok(Command::Test {
            quick: false,
            cached: false,
        }),
        ["test", "--quick", "--no-cache"] | ["test", "--no-cache", "--quick"] => {
            Ok(Command::Test {
                quick: true,
                cached: false,
            })
        }
        ["slot", "open", branch] => Ok(Command::Slot(SlotCommand::Open {
            branch: branch.to_string(),
            base: "HEAD".to_string(),
        })),
        ["slot", "open", branch, base] => Ok(Command::Slot(SlotCommand::Open {
            branch: branch.to_string(),
            base: base.to_string(),
        })),
        ["slot", "close", branch] => Ok(Command::Slot(SlotCommand::Close {
            branch: branch.to_string(),
        })),
        ["slot", "list"] => Ok(Command::Slot(SlotCommand::List)),
        ["slot", "refresh"] => Ok(Command::Slot(SlotCommand::Refresh)),
        ["sheets"] => Ok(Command::Sheets),
        ["package"] => Ok(Command::Package),
        ["site"] => Ok(Command::Site { release: false }),
        ["site", "--release"] => Ok(Command::Site { release: true }),
        ["web"] => Ok(Command::Web { release: false }),
        ["web", "--release"] => Ok(Command::Web { release: true }),
        _ => bail!("{USAGE}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(line: &str) -> Vec<String> {
        line.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn parses_every_command() {
        assert_eq!(parse(&args("ci")).unwrap(), Command::Ci);
        for (line, quick, cached) in [
            ("test", false, true),
            ("test --quick", true, true),
            ("test --no-cache", false, false),
            ("test --quick --no-cache", true, false),
            ("test --no-cache --quick", true, false),
        ] {
            assert_eq!(
                parse(&args(line)).unwrap(),
                Command::Test { quick, cached },
                "{line}"
            );
        }
        for (line, command) in [
            (
                "slot open feature/a",
                SlotCommand::Open {
                    branch: "feature/a".into(),
                    base: "HEAD".into(),
                },
            ),
            (
                "slot open feature/a main",
                SlotCommand::Open {
                    branch: "feature/a".into(),
                    base: "main".into(),
                },
            ),
            (
                "slot close feature/a",
                SlotCommand::Close {
                    branch: "feature/a".into(),
                },
            ),
            ("slot list", SlotCommand::List),
            ("slot refresh", SlotCommand::Refresh),
        ] {
            assert_eq!(
                parse(&args(line)).unwrap(),
                Command::Slot(command),
                "{line}"
            );
        }
        assert_eq!(parse(&args("sheets")).unwrap(), Command::Sheets);
        assert_eq!(parse(&args("package")).unwrap(), Command::Package);
        assert_eq!(
            parse(&args("site")).unwrap(),
            Command::Site { release: false }
        );
        assert_eq!(
            parse(&args("site --release")).unwrap(),
            Command::Site { release: true }
        );
        assert_eq!(
            parse(&args("web")).unwrap(),
            Command::Web { release: false }
        );
        assert_eq!(
            parse(&args("web --release")).unwrap(),
            Command::Web { release: true }
        );
    }

    #[test]
    fn rejects_unknown_input() {
        for line in [
            "",
            "build",
            "web --fast",
            "serve",
            "ci extra",
            "test --fast",
            "test --quick --quick",
            "package --release",
            "site --fast",
            "slot",
            "slot open",
            "slot close",
            "slot list extra",
        ] {
            assert!(parse(&args(line)).is_err(), "{line}");
        }
    }
}
