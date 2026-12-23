use anyhow::{Result, bail};

pub const USAGE: &str = "usage : cargo xtask <ci | web [--release] | sheets | package | site [--release] | mobile android-libs [--release] | mobile android [--release] | mobile ios [--simulator] [--release]>";

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Ci,
    Web { release: bool },
    Sheets,
    Package,
    Site { release: bool },
    AndroidLibs { release: bool },
    Android { release: bool },
    Ios { simulator: bool, release: bool },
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
        ["mobile", "ios", flags @ ..] => ios(flags),
        _ => bail!("{USAGE}"),
    }
}

fn ios(flags: &[&str]) -> Result<Command> {
    let (simulator, release) = match flags {
        [] => (false, false),
        ["--simulator"] => (true, false),
        ["--release"] => (false, true),
        ["--simulator", "--release"] => (true, true),
        _ => bail!("{USAGE}"),
    };
    Ok(Command::Ios { simulator, release })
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
    fn parses_the_ios_command() {
        for (line, simulator, release) in [
            ("mobile ios", false, false),
            ("mobile ios --simulator", true, false),
            ("mobile ios --release", false, true),
            ("mobile ios --simulator --release", true, true),
        ] {
            assert_eq!(
                parse(&args(line)).unwrap(),
                Command::Ios { simulator, release },
                "{line}"
            );
        }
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
            "mobile ios --fast",
            "mobile ios --release --simulator",
            "mobile android-libs --fast",
            "mobile android --fast",
        ] {
            assert!(parse(&args(line)).is_err(), "{line}");
        }
    }
}
