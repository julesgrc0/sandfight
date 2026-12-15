use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, bail};

use crate::run::{cargo, run_step, workspace_root};

pub fn platform_name(os: &str) -> Result<&'static str> {
    match os {
        "macos" => Ok("macos"),
        "linux" => Ok("linux"),
        "windows" => Ok("windows"),
        other => bail!("système non pris en charge : {other}"),
    }
}

pub fn arch_name(arch: &str) -> Result<&'static str> {
    match arch {
        "aarch64" => Ok("arm64"),
        "x86_64" => Ok("x64"),
        other => bail!("architecture non prise en charge : {other}"),
    }
}

pub fn archive_name(os: &str, arch: &str) -> Result<String> {
    let extension = if os == "windows" { "zip" } else { "tar.gz" };
    Ok(format!(
        "sandfight-{}-{}.{extension}",
        platform_name(os)?,
        arch_name(arch)?
    ))
}

pub fn executable_name(os: &str) -> &'static str {
    if os == "windows" {
        "sandfight.exe"
    } else {
        "sandfight"
    }
}

pub fn archive_files(os: &str) -> [&'static str; 3] {
    [executable_name(os), "README.md", "CREDITS.md"]
}

pub fn archive_args(os: &str, archive: &Path, stage: &Path) -> Vec<String> {
    let mode = if os == "windows" { "-a" } else { "-z" };
    let mut args = vec![
        mode.to_string(),
        "-c".to_string(),
        "-f".to_string(),
        archive.display().to_string(),
        "-C".to_string(),
        stage.display().to_string(),
    ];
    args.extend(archive_files(os).map(String::from));
    args
}

pub fn package() -> Result<()> {
    let os = std::env::consts::OS;
    let name = archive_name(os, std::env::consts::ARCH)?;
    let root = workspace_root();
    run_step(
        cargo().args(["build", "--release", "-p", "sf-app"]),
        "build release sf-app",
    )?;
    let dist = root.join("target").join("dist");
    let stage = dist.join("stage");
    if stage.exists() {
        std::fs::remove_dir_all(&stage)
            .with_context(|| format!("nettoyage de {}", stage.display()))?;
    }
    std::fs::create_dir_all(&stage).with_context(|| format!("création de {}", stage.display()))?;
    let executable = executable_name(os);
    let built = root.join("target").join("release").join(executable);
    std::fs::copy(&built, stage.join(executable))
        .with_context(|| format!("copie de {}", built.display()))?;
    for document in ["README.md", "CREDITS.md"] {
        std::fs::copy(root.join(document), stage.join(document))
            .with_context(|| format!("copie de {document}"))?;
    }
    let archive = dist.join(&name);
    if archive.exists() {
        std::fs::remove_file(&archive)
            .with_context(|| format!("suppression de {}", archive.display()))?;
    }
    let mut tar = Command::new("tar");
    tar.args(archive_args(os, &archive, &stage));
    run_step(&mut tar, "archive")?;
    std::fs::remove_dir_all(&stage).with_context(|| format!("nettoyage de {}", stage.display()))?;
    println!("archive : {}", archive.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn archive_names_follow_the_release_contract() {
        assert_eq!(
            archive_name("macos", "aarch64").unwrap(),
            "sandfight-macos-arm64.tar.gz"
        );
        assert_eq!(
            archive_name("macos", "x86_64").unwrap(),
            "sandfight-macos-x64.tar.gz"
        );
        assert_eq!(
            archive_name("linux", "x86_64").unwrap(),
            "sandfight-linux-x64.tar.gz"
        );
        assert_eq!(
            archive_name("windows", "x86_64").unwrap(),
            "sandfight-windows-x64.zip"
        );
    }

    #[test]
    fn unknown_platforms_are_rejected() {
        assert!(archive_name("freebsd", "x86_64").is_err());
        assert!(archive_name("linux", "riscv64").is_err());
    }

    #[test]
    fn archive_lists_the_executable_and_documents() {
        assert_eq!(
            archive_files("linux"),
            ["sandfight", "README.md", "CREDITS.md"]
        );
        assert_eq!(
            archive_files("windows"),
            ["sandfight.exe", "README.md", "CREDITS.md"]
        );
    }

    #[test]
    fn tar_arguments_pick_the_format() {
        let unix = archive_args("macos", Path::new("/o/a.tar.gz"), Path::new("/s"));
        assert_eq!(unix[..6], ["-z", "-c", "-f", "/o/a.tar.gz", "-C", "/s"]);
        assert_eq!(unix[6..], ["sandfight", "README.md", "CREDITS.md"]);
        let windows = archive_args("windows", Path::new("/o/a.zip"), Path::new("/s"));
        assert_eq!(windows[0], "-a");
        assert_eq!(windows[6], "sandfight.exe");
    }
}
