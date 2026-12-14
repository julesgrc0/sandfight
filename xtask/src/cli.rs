use anyhow::{Result, bail};

pub const USAGE: &str = "usage : cargo xtask <ci | web [--release] | serve [--port N] | sheets>";
pub const DEFAULT_PORT: u16 = 8080;

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Ci,
    Web { release: bool },
    Serve { port: u16 },
    Sheets,
}

pub fn parse(args: &[String]) -> Result<Command> {
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words.as_slice() {
        ["ci"] => Ok(Command::Ci),
        ["sheets"] => Ok(Command::Sheets),
        ["web"] => Ok(Command::Web { release: false }),
        ["web", "--release"] => Ok(Command::Web { release: true }),
        ["serve"] => Ok(Command::Serve { port: DEFAULT_PORT }),
        ["serve", "--port", port] => match port.parse::<u16>() {
            Ok(port) if port > 0 => Ok(Command::Serve { port }),
            _ => bail!("port invalide : {port}\n{USAGE}"),
        },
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
        assert_eq!(
            parse(&args("web")).unwrap(),
            Command::Web { release: false }
        );
        assert_eq!(
            parse(&args("web --release")).unwrap(),
            Command::Web { release: true }
        );
        assert_eq!(
            parse(&args("serve")).unwrap(),
            Command::Serve { port: 8080 }
        );
        assert_eq!(
            parse(&args("serve --port 9000")).unwrap(),
            Command::Serve { port: 9000 }
        );
    }

    #[test]
    fn rejects_unknown_input() {
        for line in [
            "",
            "build",
            "web --fast",
            "serve --port 0",
            "serve --port http",
            "serve --port",
            "ci extra",
        ] {
            assert!(parse(&args(line)).is_err(), "{line}");
        }
    }
}
