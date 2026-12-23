use anyhow::{Result, bail};

pub const USAGE: &str = "usage : cargo xtask <ci | test [--quick] [--no-cache] | web [--release] | sheets | package | site [--release]>";

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Ci,
    Test { quick: bool, cached: bool },
    Web { release: bool },
    Sheets,
    Package,
    Site { release: bool },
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
        ] {
            assert!(parse(&args(line)).is_err(), "{line}");
        }
    }
}
