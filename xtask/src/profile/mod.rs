pub mod report;
#[cfg(test)]
mod sample;
pub mod text;

use std::fs;
use std::io::{ErrorKind, Write};
use std::path::Path;

use anyhow::{Context, Result, anyhow, bail};
use sf_profile::{Recording, Timeline};

use crate::cli::ProfileCommand;
use report::Report;

pub fn load(path: &Path) -> Result<Recording> {
    let failed = |error: &dyn std::fmt::Display| anyhow!("{} : {error}", path.display());
    let bytes = fs::read(path).map_err(|error| failed(&error))?;
    Recording::parse(&bytes).map_err(|error| failed(&error))
}

fn print(text: &str) -> Result<()> {
    match std::io::stdout().write_all(text.as_bytes()) {
        Err(error) if error.kind() != ErrorKind::BrokenPipe => {
            Err(error).context("écriture du rapport")
        }
        _ => Ok(()),
    }
}

pub fn run(command: ProfileCommand) -> Result<()> {
    match command {
        ProfileCommand::Report {
            file,
            span: None,
            json,
        } => {
            let recording = load(&file)?;
            let report = Report::of(&recording, &Timeline::of(&recording));
            if json {
                print(&format!("{}\n", serde_json::to_string_pretty(&report)?))
            } else {
                print(&text::report(&report))
            }
        }
        _ => bail!("commande du profileur pas encore disponible"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unreadable_file_is_named_in_the_error() {
        let error = load(Path::new("absent/partie.sfp")).unwrap_err();
        assert!(error.to_string().starts_with("absent/partie.sfp : "));
    }
}
