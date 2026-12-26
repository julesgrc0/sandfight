use std::ffi::OsString;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};

use super::{PROFILES_FOLDER, load, print, report};
use crate::cli::RecordOptions;
use crate::mobile::target_dir;
use crate::run::{cargo, run_step, workspace_root};
use crate::site::{ensure_bun, ensure_site, site_dir};
use crate::web;

const SCREEN: &str = "-screen 0 1280x720x24";
const SCREEN_VARIABLES: [&str; 2] = ["DISPLAY", "WAYLAND_DISPLAY"];
const WEB_FOLDER: &str = "web-profil";

fn git(args: &[&str]) -> Result<String> {
    let out = Command::new("git")
        .args(args)
        .current_dir(workspace_root())
        .output()
        .context("git est introuvable")?;
    if !out.status.success() {
        bail!("git {} a échoué", args.join(" "));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn revision_label(commit: &str, changes: &str) -> String {
    let mark = if changes.trim().is_empty() {
        ""
    } else {
        "-modifie"
    };
    format!("{}{mark}", commit.trim())
}

fn default_path(options: &RecordOptions, revision: &str) -> PathBuf {
    let platform = if options.web { "web" } else { "natif" };
    let online = options.net.as_ref().map_or_else(String::new, |net| {
        let role = options.role.as_deref().unwrap_or("invite");
        format!("-{net}-{role}")
    });
    let name = format!(
        "{platform}-{}-{}{online}-{revision}.sfprof",
        options.scenario, options.size
    );
    target_dir().join(PROFILES_FOLDER).join(name.to_lowercase())
}

fn passed_options(options: &RecordOptions) -> impl Iterator<Item = (&'static str, &str)> {
    [
        ("net", &options.net),
        ("role", &options.role),
        ("preset", &options.preset),
    ]
    .into_iter()
    .filter_map(|(key, value)| Some((key, value.as_deref()?)))
}

fn query(options: &RecordOptions) -> String {
    let mut query = format!(
        "profile={}&scenario={}&size={}&seed={}",
        options.seconds, options.scenario, options.size, options.seed
    );
    for (key, value) in passed_options(options) {
        query.push_str(&format!("&{key}={value}"));
    }
    query
}

fn arguments(options: &RecordOptions, out: &Path) -> Vec<OsString> {
    let mut arguments: Vec<OsString> = [
        "--profile",
        &options.seconds.to_string(),
        "--scenario",
        &options.scenario,
        "--size",
        &options.size,
        "--seed",
        &options.seed.to_string(),
    ]
    .map(OsString::from)
    .into();
    for (key, value) in passed_options(options) {
        arguments.push(format!("--{key}").into());
        arguments.push(value.into());
    }
    arguments.push("--out".into());
    arguments.push(out.into());
    arguments
}

fn launcher(binary: &Path, screenless: bool, xvfb: bool) -> Result<Command> {
    if !screenless {
        return Ok(Command::new(binary));
    }
    if !xvfb {
        bail!("aucun écran : installe xvfb ou enregistre avec --web");
    }
    let mut command = Command::new("xvfb-run");
    command.args(["-a", "-s", SCREEN]).arg(binary);
    Ok(command)
}

fn screenless() -> bool {
    cfg!(target_os = "linux")
        && SCREEN_VARIABLES
            .iter()
            .all(|name| std::env::var_os(name).is_none_or(|value| value.is_empty()))
}

fn record_native(options: &RecordOptions, out: &Path) -> Result<()> {
    let binary = target_dir()
        .join("release")
        .join(format!("sandfight{}", std::env::consts::EXE_SUFFIX));
    let xvfb = Command::new("xvfb-run").arg("--help").output().is_ok();
    let mut game = launcher(&binary, screenless(), xvfb)?;
    let mut build = cargo();
    build.args([
        "build",
        "--release",
        "-p",
        "sf-app",
        "--features",
        "profile",
    ]);
    run_step(&mut build, "build sf-app avec profil")?;
    game.args(arguments(options, out))
        .current_dir(workspace_root());
    run_step(&mut game, "enregistrement natif")
}

fn record_web(options: &RecordOptions, out: &Path) -> Result<()> {
    let site = site_dir();
    ensure_site(&site)?;
    ensure_bun()?;
    let dist = web::build_into("web", &["profile"], WEB_FOLDER)?;
    let bun = |label: &str, args: &[&std::ffi::OsStr]| {
        run_step(Command::new("bun").args(args).current_dir(&site), label)
    };
    bun("bun install", &["install".as_ref()])?;
    bun(
        "enregistrement web",
        &[
            "scripts/profile-record.ts".as_ref(),
            dist.as_os_str(),
            out.as_os_str(),
            query(options).as_ref(),
        ],
    )
}

fn remove_previous(out: &Path) -> Result<()> {
    match fs::remove_file(out) {
        Err(error) if error.kind() != ErrorKind::NotFound => {
            Err(error).with_context(|| format!("suppression de {}", out.display()))
        }
        _ => Ok(()),
    }
}

pub fn run(options: &RecordOptions) -> Result<()> {
    let revision = revision_label(
        &git(&["rev-parse", "--short", "HEAD"])?,
        &git(&["status", "--porcelain", "--untracked-files=no"])?,
    );
    let out = options
        .out
        .clone()
        .unwrap_or_else(|| default_path(options, &revision));
    let out = std::path::absolute(&out).with_context(|| format!("chemin {}", out.display()))?;
    let written = || format!("écriture de {}", out.display());
    if let Some(folder) = out.parent() {
        fs::create_dir_all(folder).with_context(written)?;
    }
    remove_previous(&out)?;
    if options.web {
        record_web(options, &out)?;
    } else {
        record_native(options, &out)?;
    }
    let mut recording = load(&out)?;
    recording.set("commit", &revision);
    fs::write(&out, recording.encode()).with_context(written)?;
    report(&out, None, false)?;
    print(&format!(
        "profil : {0}\ntimeline : cargo xtask profile view {0}\n",
        out.display()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options() -> RecordOptions {
        RecordOptions {
            scenario: "partie".into(),
            size: "Immense".into(),
            seconds: 20,
            seed: 1,
            web: false,
            out: None,
            net: None,
            role: None,
            preset: None,
        }
    }

    #[test]
    fn the_default_file_names_the_run() {
        let folder = target_dir().join("profils");
        assert_eq!(
            default_path(&options(), "739254b"),
            folder.join("natif-partie-immense-739254b.sfprof")
        );
        let web = RecordOptions {
            scenario: "Tout".into(),
            size: "Petite".into(),
            web: true,
            ..options()
        };
        assert_eq!(
            default_path(&web, "739254b"),
            folder.join("web-tout-petite-739254b.sfprof")
        );
    }

    #[test]
    fn a_modified_tree_is_named_as_such() {
        assert_eq!(revision_label("739254b\n", ""), "739254b");
        let modified = revision_label("739254b\n", " M xtask/src/cli.rs\n");
        assert_eq!(modified, "739254b-modifie");
        assert!(
            default_path(&options(), &modified)
                .ends_with("natif-partie-immense-739254b-modifie.sfprof")
        );
    }

    #[test]
    fn the_query_and_the_arguments_carry_the_same_options() {
        let asked = RecordOptions {
            scenario: "deluge".into(),
            size: "Grande".into(),
            seconds: 12,
            seed: 7,
            ..options()
        };
        assert_eq!(
            query(&asked),
            "profile=12&scenario=deluge&size=Grande&seed=7"
        );
        assert_eq!(
            arguments(&asked, Path::new("a.sfprof")),
            [
                "--profile",
                "12",
                "--scenario",
                "deluge",
                "--size",
                "Grande",
                "--seed",
                "7",
                "--out",
                "a.sfprof"
            ]
        );
    }

    #[test]
    fn an_online_run_is_named_after_its_network_and_role() {
        let folder = target_dir().join("profils");
        let online = RecordOptions {
            net: Some("moyen".into()),
            ..options()
        };
        assert_eq!(
            default_path(&online, "739254b"),
            folder.join("natif-partie-immense-moyen-invite-739254b.sfprof")
        );
        let hosted = RecordOptions {
            role: Some("hote".into()),
            web: true,
            ..online
        };
        assert_eq!(
            default_path(&hosted, "739254b"),
            folder.join("web-partie-immense-moyen-hote-739254b.sfprof")
        );
    }

    #[test]
    fn the_network_and_the_role_reach_the_game_as_given() {
        let asked = RecordOptions {
            net: Some("x".into()),
            role: Some("hote".into()),
            ..options()
        };
        assert_eq!(
            query(&asked),
            "profile=20&scenario=partie&size=Immense&seed=1&net=x&role=hote"
        );
        assert_eq!(
            arguments(&asked, Path::new("a.sfprof"))[8..],
            ["--net", "x", "--role", "hote", "--out", "a.sfprof"]
        );
    }

    #[test]
    fn the_preset_reaches_the_game_when_named() {
        let asked = RecordOptions {
            preset: Some("qualite".into()),
            ..options()
        };
        assert_eq!(
            query(&asked),
            "profile=20&scenario=partie&size=Immense&seed=1&preset=qualite"
        );
        assert_eq!(
            arguments(&asked, Path::new("a.sfprof"))[8..],
            ["--preset", "qualite", "--out", "a.sfprof"]
        );
    }

    #[test]
    fn a_previous_recording_is_removed_before_the_run() {
        let name = format!("sf-xtask-record-{}.sfprof", std::process::id());
        let out = std::env::temp_dir().join(name);
        fs::write(&out, "ancien").unwrap();
        remove_previous(&out).unwrap();
        assert!(!out.exists());
        remove_previous(&out).unwrap();
    }

    #[test]
    fn a_machine_without_a_screen_goes_through_xvfb_or_says_why() {
        let binary = Path::new("sandfight");
        let direct = launcher(binary, false, false).unwrap();
        assert_eq!(direct.get_program(), "sandfight");
        assert_eq!(direct.get_args().count(), 0);
        let virtual_screen = launcher(binary, true, true).unwrap();
        assert_eq!(virtual_screen.get_program(), "xvfb-run");
        assert_eq!(
            virtual_screen.get_args().collect::<Vec<_>>(),
            ["-a", "-s", "-screen 0 1280x720x24", "sandfight"]
        );
        let error = launcher(binary, true, false).unwrap_err();
        assert_eq!(
            error.to_string(),
            "aucun écran : installe xvfb ou enregistre avec --web"
        );
    }
}
