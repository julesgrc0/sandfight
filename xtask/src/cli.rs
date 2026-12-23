use anyhow::{Result, bail};

pub const USAGE: &str = "usage : cargo xtask <ci | web [--release] | sheets | package | site [--release] | mobile android-libs [--release] | mobile android [--release]>";

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Ci,
    Web { release: bool },
    Sheets,
    Package,
    Site { release: bool },
    AndroidLibs { release: bool },
    Android { release: bool },
}

pub fn parse(args: &[String]) -> Result<Command> {
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words.as_slice() {
        ["ci"] => Ok(Command::Ci),
        ["sheets"] => Ok(Command::Sheets),
        ["package"] => Ok(Command::Package),
        ["site"] => Ok(Command::Site { release: false }),
        ["site", "--release"] => Ok(Command::Site { release: true }),
        ["web"] => Ok(Command::Web { release: false }),
        ["web", "--release"] => Ok(Command::Web { release: true }),
        ["mobile", "android"] => Ok(Command::Android { release: false }),
        ["mobile", "android", "--release"] => Ok(Command::Android { release: true }),
        ["mobile", "android-libs"] => Ok(Command::AndroidLibs { release: false }),
        ["mobile", "android-libs", "--release"] => Ok(Command::AndroidLibs { release: true }),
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
        assert_eq!(
            parse(&args("mobile android-libs")).unwrap(),
            Command::AndroidLibs { release: false }
        );
        assert_eq!(
            parse(&args("mobile android-libs --release")).unwrap(),
            Command::AndroidLibs { release: true }
        );
        assert_eq!(
            parse(&args("mobile android")).unwrap(),
            Command::Android { release: false }
        );
        assert_eq!(
            parse(&args("mobile android --release")).unwrap(),
            Command::Android { release: true }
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
            "package --release",
            "site --fast",
            "mobile",
            "mobile ios-libs",
            "mobile android-libs --fast",
            "mobile android --fast",
        ] {
            assert!(parse(&args(line)).is_err(), "{line}");
        }
    }
}
