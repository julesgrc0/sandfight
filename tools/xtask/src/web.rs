use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};

use crate::run::{PACKAGE_VARIABLES, cargo, run_step, workspace_root};
use crate::{budget, shipped};

pub const WEB_TARGET: &str = "wasm32-unknown-emscripten";
pub const BINDGEN_VAR: &str = "BINDGEN_EXTRA_CLANG_ARGS_wasm32_unknown_emscripten";
pub const CLEARED_VARS: [&str; 3] = [
    "RUSTFLAGS",
    "CARGO_ENCODED_RUSTFLAGS",
    "CARGO_BUILD_RUSTFLAGS",
];
pub const DIST_FILES: [&str; 2] = ["sandfight.js", "sandfight.wasm"];

pub fn cargo_profile(release: bool) -> &'static str {
    if release { "web" } else { "dev" }
}

pub fn output_folder(profile: &str) -> &str {
    if profile == "dev" { "debug" } else { profile }
}

pub fn build_args(profile: &str, features: &[&str]) -> Vec<String> {
    let mut args: Vec<String> = ["build", "-p", "sf-app", "--target", WEB_TARGET]
        .map(String::from)
        .into();
    if profile != "dev" {
        args.extend(["--profile".to_string(), profile.to_string()]);
    }
    if !features.is_empty() {
        args.extend(["--features".to_string(), features.join(",")]);
    }
    args
}

pub fn parse_env_dump(dump: &[u8]) -> HashMap<String, String> {
    String::from_utf8_lossy(dump)
        .split('\0')
        .filter_map(|entry| entry.split_once('='))
        .filter(|(key, _)| !key.is_empty())
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect()
}

pub fn sysroot_arg(cache: &str) -> String {
    format!("--sysroot={}/sysroot", cache.trim())
}

pub enum Emsdk {
    OnPath,
    Script(PathBuf),
}

pub fn find_emsdk() -> Result<Emsdk> {
    let emcc_ready = Command::new("emcc")
        .arg("--version")
        .output()
        .is_ok_and(|out| out.status.success());
    if emcc_ready {
        return Ok(Emsdk::OnPath);
    }
    let emsdk = std::env::var_os("EMSDK")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join("emsdk")))
        .context("emsdk introuvable : définissez EMSDK ou installez emsdk dans ~/emsdk")?;
    let script = emsdk.join("emsdk_env.sh");
    if !script.is_file() {
        bail!(
            "emsdk introuvable : {} n'existe pas (voir docs/research/raylib-rs.md section 4)",
            script.display()
        );
    }
    Ok(Emsdk::Script(script))
}

fn emsdk_env() -> Result<HashMap<String, String>> {
    let Emsdk::Script(script) = find_emsdk()? else {
        return Ok(HashMap::new());
    };
    let out = Command::new("bash")
        .args(["-c", ". \"$1\" >/dev/null 2>&1 && env -0", "emsdk_env"])
        .arg(&script)
        .output()
        .context("bash est requis pour charger emsdk_env.sh")?;
    if !out.status.success() {
        bail!("échec du chargement de {}", script.display());
    }
    Ok(parse_env_dump(&out.stdout))
}

fn em_config_cache(env: &HashMap<String, String>) -> Result<String> {
    let out = Command::new("em-config")
        .arg("CACHE")
        .envs(env)
        .output()
        .context("em-config introuvable : emsdk est-il activé ?")?;
    if !out.status.success() {
        bail!("em-config CACHE a échoué");
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn copy_file(from: &Path, to: &Path) -> Result<()> {
    std::fs::copy(from, to)
        .with_context(|| format!("copie de {} vers {}", from.display(), to.display()))?;
    Ok(())
}

fn build_command(env: &HashMap<String, String>, cache: &str, args: &[String]) -> Command {
    let mut command = cargo();
    command.envs(env);
    for var in CLEARED_VARS.iter().chain(PACKAGE_VARIABLES.iter()) {
        command.env_remove(var);
    }
    command.env(BINDGEN_VAR, sysroot_arg(cache)).args(args);
    command
}

pub fn build(release: bool) -> Result<PathBuf> {
    let dist = build_into(cargo_profile(release), &[], "web-dist")?;
    if release {
        for name in DIST_FILES {
            shipped::refuse_dev_tools(&dist.join(name))?;
        }
        shipped::require_page_bridge(&dist.join("sandfight.js"))?;
    }
    Ok(dist)
}

pub fn build_into(profile: &str, features: &[&str], folder: &str) -> Result<PathBuf> {
    let root = workspace_root();
    let env = emsdk_env()?;
    let cache = em_config_cache(&env)?;
    let mut command = build_command(&env, &cache, &build_args(profile, features));
    run_step(&mut command, "build wasm32-unknown-emscripten")?;
    let out_dir = root
        .join("target")
        .join(WEB_TARGET)
        .join(output_folder(profile));
    let dist = root.join("target").join(folder);
    std::fs::create_dir_all(&dist).with_context(|| format!("création de {}", dist.display()))?;
    for name in DIST_FILES {
        copy_file(&out_dir.join(name), &dist.join(name))?;
    }
    let wasm_bytes = std::fs::metadata(dist.join("sandfight.wasm"))?.len();
    println!(
        "web : {} (sandfight.wasm {wasm_bytes} octets)",
        dist.display()
    );
    Ok(dist)
}

pub fn check_budget(dist: &Path) -> Result<()> {
    let budgets = budget::read(&workspace_root().join(budget::BUDGETS_FILE))?;
    let mut total = 0;
    for name in DIST_FILES {
        let path = dist.join(name);
        let contents =
            std::fs::read(&path).with_context(|| format!("lecture de {}", path.display()))?;
        total += budget::gzip_bytes(&contents)?;
    }
    println!(
        "web : {total} octets en gzip, budget {}",
        budgets.web_gzip_bytes
    );
    budget::enforce(total, budgets.web_gzip_bytes)
}

pub fn run(release: bool) -> Result<()> {
    let dist = build(release)?;
    if release {
        check_budget(&dist)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn env_dump_is_split_on_nul() {
        let env = parse_env_dump(b"PATH=/a:/b\0EMSDK=/home/u/emsdk\0\0=ignored\0");
        assert_eq!(env.len(), 2);
        assert_eq!(env["PATH"], "/a:/b");
        assert_eq!(env["EMSDK"], "/home/u/emsdk");
    }

    #[test]
    fn values_may_contain_equals() {
        let env = parse_env_dump(b"EMCC_CFLAGS=-sA=1 -sB=2\0");
        assert_eq!(env["EMCC_CFLAGS"], "-sA=1 -sB=2");
    }

    #[test]
    fn sysroot_follows_cache() {
        assert_eq!(
            sysroot_arg("/home/u/emsdk/upstream/emscripten/cache\n"),
            "--sysroot=/home/u/emsdk/upstream/emscripten/cache/sysroot"
        );
    }

    #[test]
    fn release_uses_web_profile() {
        assert_eq!(output_folder(cargo_profile(true)), "web");
        assert_eq!(output_folder(cargo_profile(false)), "debug");
        assert_eq!(
            build_args(cargo_profile(false), &[]),
            [
                "build",
                "-p",
                "sf-app",
                "--target",
                "wasm32-unknown-emscripten"
            ]
        );
        assert_eq!(
            build_args(cargo_profile(true), &[]),
            [
                "build",
                "-p",
                "sf-app",
                "--target",
                "wasm32-unknown-emscripten",
                "--profile",
                "web"
            ]
        );
    }

    #[test]
    fn features_are_passed_to_cargo() {
        assert_eq!(
            build_args("web", &["profile", "autre"]),
            [
                "build",
                "-p",
                "sf-app",
                "--target",
                "wasm32-unknown-emscripten",
                "--profile",
                "web",
                "--features",
                "profile,autre"
            ]
        );
        assert_eq!(output_folder("dev"), "debug");
        assert_eq!(output_folder("web"), "web");
    }

    #[test]
    fn the_web_build_forgets_the_variables_of_xtask() {
        let forgotten: Vec<&str> = PACKAGE_VARIABLES
            .iter()
            .chain(CLEARED_VARS.iter())
            .copied()
            .collect();
        let env: HashMap<String, String> = forgotten
            .iter()
            .chain(["EMSDK"].iter())
            .map(|name| (name.to_string(), "value".to_string()))
            .collect();
        let command = build_command(&env, "/cache", &build_args("dev", &[]));
        let value = |name: &str| {
            command
                .get_envs()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| value)
        };
        for name in forgotten {
            assert_eq!(value(name), Some(None), "{name}");
        }
        assert_eq!(value("EMSDK"), Some(Some("value".as_ref())));
    }

    #[test]
    fn rustflags_are_cleared() {
        for var in [
            "RUSTFLAGS",
            "CARGO_ENCODED_RUSTFLAGS",
            "CARGO_BUILD_RUSTFLAGS",
        ] {
            assert!(CLEARED_VARS.contains(&var), "{var}");
        }
    }
}
