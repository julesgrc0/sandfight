pub mod diff;
pub mod export;
pub mod report;
#[cfg(test)]
mod sample;
pub mod text;

use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow, bail};
use serde::Serialize;
use sf_profile::{Recording, Timeline};

use crate::cli::{FrameChoice, ProfileCommand};
use diff::Diff;
use report::{FrameView, Report, SpanDetail};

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

fn print_json(value: &impl Serialize) -> Result<()> {
    print(&format!("{}\n", serde_json::to_string_pretty(value)?))
}

fn report(file: &Path, span: Option<&str>, json: bool) -> Result<()> {
    let recording = load(file)?;
    let timeline = Timeline::of(&recording);
    if let Some(key) = span {
        let detail = SpanDetail::of(&recording, &timeline, key)?;
        if json {
            print_json(&detail)
        } else {
            print(&text::span(&detail))
        }
    } else {
        let report = Report::of(&recording, &timeline);
        if json {
            print_json(&report)
        } else {
            print(&text::report(&report))
        }
    }
}

fn frame(file: &Path, choice: &FrameChoice) -> Result<()> {
    let recording = load(file)?;
    let number = match choice {
        FrameChoice::Number(number) => Some(*number),
        FrameChoice::Worst => None,
    };
    let view = FrameView::of(&recording, &Timeline::of(&recording), number)?;
    print(&text::frame(&view))
}

fn compared(file: &Path) -> Result<Report> {
    let recording = load(file)?;
    let report = Report::of(&recording, &Timeline::of(&recording));
    if report.frames == 0 {
        bail!("{} : aucune image à comparer", file.display());
    }
    Ok(report)
}

fn compare(before: &Path, after: &Path, threshold: u32) -> Result<()> {
    let diff = Diff::of(&compared(before)?, &compared(after)?, threshold);
    print(&text::diff(&diff))?;
    diff.verdict()
}

fn export(file: &Path, out: Option<PathBuf>) -> Result<()> {
    let out = out.unwrap_or_else(|| file.with_extension("json"));
    if out == file {
        bail!(
            "{} : l'export écraserait l'enregistrement, utiliser --out",
            file.display()
        );
    }
    let recording = load(file)?;
    let trace = export::chrome_trace(&recording, &Timeline::of(&recording));
    fs::write(&out, trace).with_context(|| format!("écriture de {}", out.display()))?;
    print(&format!("trace écrite dans {}\n", out.display()))
}

pub fn run(command: ProfileCommand) -> Result<()> {
    match command {
        ProfileCommand::Report { file, span, json } => report(&file, span.as_deref(), json),
        ProfileCommand::Frame {
            file,
            frame: choice,
        } => frame(&file, &choice),
        ProfileCommand::Diff {
            before,
            after,
            threshold,
        } => compare(&before, &after, threshold),
        ProfileCommand::Export { file, out } => export(&file, out),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_export_never_overwrites_its_recording() {
        let error = export(Path::new("partie.json"), None).unwrap_err();
        assert!(error.to_string().contains("--out"));
    }

    #[test]
    fn an_unreadable_file_is_named_in_the_error() {
        let error = load(Path::new("absent/partie.sfp")).unwrap_err();
        assert!(error.to_string().starts_with("absent/partie.sfp : "));
    }
}
