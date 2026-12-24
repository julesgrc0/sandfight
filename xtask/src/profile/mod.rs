pub mod diff;
pub mod export;
mod record;
pub mod report;
#[cfg(test)]
mod sample;
pub mod text;
pub mod view;

use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, anyhow, bail};
use serde::Serialize;
use sf_profile::{Recording, Timeline};

use crate::cli::{FrameChoice, ProfileCommand};
use crate::mobile::target_dir;
use diff::Diff;
use report::{FrameView, Report, SpanDetail};

const PROFILES_FOLDER: &str = "profils";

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

fn page_path(file: &Path, other: Option<&Path>) -> PathBuf {
    let names: Vec<String> = [Some(file), other]
        .into_iter()
        .flatten()
        .map(|path| {
            path.file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    target_dir()
        .join(PROFILES_FOLDER)
        .join(format!("{}.html", names.join("-")))
}

fn opener(page: &Path) -> Command {
    let mut command = if cfg!(target_os = "macos") {
        Command::new("open")
    } else if cfg!(windows) {
        let mut command = Command::new("cmd");
        command.args(["/C", "start", ""]);
        command
    } else {
        Command::new("xdg-open")
    };
    command.arg(page);
    command
}

fn view_page(file: &Path, other: Option<&Path>, open: bool) -> Result<()> {
    let recordings = [Some(file), other]
        .into_iter()
        .flatten()
        .map(|path| {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            Ok((name.into_owned(), load(path)?))
        })
        .collect::<Result<Vec<_>>>()?;
    let page = view::page(&recordings)?;
    let out = page_path(file, other);
    let written = || format!("écriture de {}", out.display());
    if let Some(folder) = out.parent() {
        fs::create_dir_all(folder).with_context(written)?;
    }
    fs::write(&out, page).with_context(written)?;
    print(&format!("page écrite dans {}\n", out.display()))?;
    if open && !opener(&out).status().is_ok_and(|status| status.success()) {
        eprintln!(
            "navigateur introuvable : ouvrir {} à la main",
            out.display()
        );
    }
    Ok(())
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
        ProfileCommand::View { file, other, open } => view_page(&file, other.as_deref(), open),
        ProfileCommand::Record(options) => record::run(&options),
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
    fn a_page_is_named_after_its_recordings() {
        let folder = target_dir().join("profils");
        assert_eq!(
            page_path(Path::new("a/partie.sfprof"), None),
            folder.join("partie.html")
        );
        assert_eq!(
            page_path(Path::new("avant.sfprof"), Some(Path::new("apres.sfprof"))),
            folder.join("avant-apres.html")
        );
    }

    #[test]
    fn an_unreadable_file_is_named_in_the_error() {
        let error = load(Path::new("absent/partie.sfprof")).unwrap_err();
        assert!(error.to_string().starts_with("absent/partie.sfprof : "));
    }
}
