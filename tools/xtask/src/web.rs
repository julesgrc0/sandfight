use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use anyhow::{Context, Result, bail};

use crate::run::{PACKAGE_VARIABLES, cargo, responds, run_step, workspace_root};
use crate::{budget, shipped, wasm_order};

pub const WEB_TARGET: &str = "wasm32-unknown-emscripten";
pub const BINDGEN_VAR: &str = "BINDGEN_EXTRA_CLANG_ARGS_wasm32_unknown_emscripten";
pub const CLEARED_VARS: [&str; 3] = [
    "RUSTFLAGS",
    "CARGO_ENCODED_RUSTFLAGS",
    "CARGO_BUILD_RUSTFLAGS",
];
pub const DIST_FILES: [&str; 2] = ["sandfight.js", "sandfight.wasm"];
pub const LANGUAGE_SOURCES: &str = "crates/sf-lang/data";
pub const LANGUAGE_DIR: &str = "lang";
pub const SHIPPED_PROFILE: &str = "web";
const COMPACT_STD_ARGS: [&str; 4] = [
    "-Z",
    "build-std=std,panic_abort",
    "-Z",
    "build-std-features=optimize_for_size",
];
const COMPACT_STD_FLAGS: [&str; 4] = [
    "-Zunstable-options",
    "-Cpanic=immediate-abort",
    "--cfg",
    "sha2_backend_soft=\"compact\"",
];
const C_FLAGS_VAR: &str = "EMCC_CFLAGS";
const SIZE_C_FLAGS: &str = "-Oz";
const REORDER_ARGS: [&str; 10] = [
    "--enable-bulk-memory",
    "--enable-bulk-memory-opt",
    "--enable-mutable-globals",
    "--enable-sign-ext",
    "--enable-nontrapping-float-to-int",
    "--enable-multivalue",
    "--enable-reference-types",
    "--enable-call-indirect-overlong",
    "--reorder-functions-by-name",
    "--strip-debug",
];

pub fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
}

pub fn rustflags_config(roots: &[(PathBuf, &str)], extra: &[&str]) -> String {
    let flags: Vec<String> = roots
        .iter()
        .map(|(path, name)| format!("'--remap-path-prefix={}={name}'", path.display()))
        .chain(extra.iter().map(|flag| format!("'{flag}'")))
        .collect();
    format!("target.{WEB_TARGET}.rustflags=[{}]", flags.join(", "))
}

fn local_roots() -> Vec<(PathBuf, &'static str)> {
    let mut roots = Vec::new();
    if let Some(home) = home_dir() {
        let cargo_home = std::env::var_os("CARGO_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".cargo"));
        let rustup_home = std::env::var_os("RUSTUP_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".rustup"));
        roots.push((home, "home"));
        roots.push((cargo_home, "cargo"));
        roots.push((rustup_home, "rustup"));
    }
    roots.push((workspace_root(), "sandfight"));
    roots
}

pub fn cargo_profile(release: bool) -> &'static str {
    if release { SHIPPED_PROFILE } else { "dev" }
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
    if responds("emcc", "--version") {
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

fn em_config(env: &HashMap<String, String>, key: &str) -> Result<String> {
    let out = Command::new("em-config")
        .arg(key)
        .envs(env)
        .output()
        .context("em-config introuvable : emsdk est-il activé ?")?;
    if !out.status.success() {
        bail!("em-config {key} a échoué");
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn copy_file(from: &Path, to: &Path) -> Result<()> {
    std::fs::copy(from, to)
        .with_context(|| format!("copie de {} vers {}", from.display(), to.display()))?;
    Ok(())
}

pub fn copy_languages(from: &Path, to: &Path) -> Result<()> {
    std::fs::create_dir_all(to).with_context(|| format!("création de {}", to.display()))?;
    let entries =
        std::fs::read_dir(from).with_context(|| format!("lecture de {}", from.display()))?;
    for entry in entries {
        let path = entry?.path();
        if path
            .extension()
            .is_some_and(|extension| extension == "lang")
            && let Some(name) = path.file_name()
        {
            copy_file(&path, &to.join(name))?;
        }
    }
    Ok(())
}

fn build_command(
    env: &HashMap<String, String>,
    cache: &str,
    profile: &str,
    args: &[String],
) -> Command {
    let mut command = cargo();
    command.envs(env);
    for var in CLEARED_VARS.iter().chain(PACKAGE_VARIABLES.iter()) {
        command.env_remove(var);
    }
    command.env(BINDGEN_VAR, sysroot_arg(cache)).args(args);
    let mut extra: &[&str] = &[];
    if profile == SHIPPED_PROFILE {
        command
            .env("RUSTC_BOOTSTRAP", "1")
            .env(C_FLAGS_VAR, SIZE_C_FLAGS)
            .args(COMPACT_STD_ARGS);
        extra = &COMPACT_STD_FLAGS;
    }
    command
        .arg("--config")
        .arg(rustflags_config(&local_roots(), extra));
    command
}

fn reorder_command(
    env: &HashMap<String, String>,
    binaryen: &str,
    input: &Path,
    output: &Path,
) -> Command {
    let mut command = Command::new(Path::new(binaryen).join("bin").join("wasm-opt"));
    command
        .envs(env)
        .arg(input)
        .args(REORDER_ARGS)
        .arg("-o")
        .arg(output);
    command
}

fn order_functions(wasm: &Path) -> Result<()> {
    let started = Instant::now();
    let bytes = std::fs::read(wasm).with_context(|| format!("lecture de {}", wasm.display()))?;
    let before = budget::gzip_bytes(&bytes)?;
    let ranked = wasm.with_extension("ranked.wasm");
    let order = wasm_order::order(&bytes)?;
    std::fs::write(&ranked, wasm_order::with_ranks(&bytes, &order)?)
        .with_context(|| format!("écriture de {}", ranked.display()))?;
    let env = emsdk_env()?;
    let binaryen = em_config(&env, "BINARYEN_ROOT")?;
    run_step(
        &mut reorder_command(&env, &binaryen, &ranked, wasm),
        "wasm-opt range les fonctions (une option --enable-* refusée : version d'emsdk trop ancienne)",
    )?;
    std::fs::remove_file(&ranked)
        .with_context(|| format!("suppression de {}", ranked.display()))?;
    let ordered = std::fs::read(wasm).with_context(|| format!("lecture de {}", wasm.display()))?;
    println!(
        "web : sandfight.wasm rangé en {:.1} s, gzip {before} puis {} octets",
        started.elapsed().as_secs_f64(),
        budget::gzip_bytes(&ordered)?
    );
    Ok(())
}

pub fn build(release: bool) -> Result<PathBuf> {
    let dist = build_into(cargo_profile(release), &[], "web-dist")?;
    if release {
        order_functions(&dist.join("sandfight.wasm"))?;
        for name in DIST_FILES {
            shipped::refuse_dev_tools(&dist.join(name))?;
            shipped::refuse_local_paths(&dist.join(name))?;
        }
        shipped::require_page_bridge(&dist.join("sandfight.js"))?;
    }
    Ok(dist)
}

fn c_flags_stamp(root: &Path) -> PathBuf {
    root.join("target")
        .join(WEB_TARGET)
        .join(SHIPPED_PROFILE)
        .join("c-flags")
}

fn c_objects_are_stale(stamp: &Path) -> bool {
    std::fs::read_to_string(stamp).map_or(true, |flags| flags != SIZE_C_FLAGS)
}

fn record_c_flags(stamp: &Path) -> Result<()> {
    if let Some(folder) = stamp.parent() {
        std::fs::create_dir_all(folder)
            .with_context(|| format!("création de {}", folder.display()))?;
    }
    std::fs::write(stamp, SIZE_C_FLAGS).with_context(|| format!("écriture de {}", stamp.display()))
}

fn clean_c_objects_command() -> Command {
    let mut command = cargo();
    command.args([
        "clean",
        "-p",
        "raylib-sys",
        "--target",
        WEB_TARGET,
        "--profile",
        SHIPPED_PROFILE,
    ]);
    command
}

pub fn build_into(profile: &str, features: &[&str], folder: &str) -> Result<PathBuf> {
    let root = workspace_root();
    let env = emsdk_env()?;
    let cache = em_config(&env, "CACHE")?;
    let mut command = build_command(&env, &cache, profile, &build_args(profile, features));
    let stamp = c_flags_stamp(&root);
    let shipped_profile = profile == SHIPPED_PROFILE;
    if shipped_profile && c_objects_are_stale(&stamp) {
        run_step(&mut clean_c_objects_command(), "cargo clean raylib-sys")?;
    }
    run_step(&mut command, "build wasm32-unknown-emscripten")?;
    if shipped_profile {
        record_c_flags(&stamp)?;
    }
    let out_dir = root
        .join("target")
        .join(WEB_TARGET)
        .join(output_folder(profile));
    let dist = root.join("target").join(folder);
    std::fs::create_dir_all(&dist).with_context(|| format!("création de {}", dist.display()))?;
    for name in DIST_FILES {
        copy_file(&out_dir.join(name), &dist.join(name))?;
    }
    copy_languages(&root.join(LANGUAGE_SOURCES), &dist.join(LANGUAGE_DIR))?;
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
    fn only_language_files_are_published() {
        let dir = crate::test_dir("sf-xtask-language-test");
        let out = dir.join("out");
        copy_languages(&workspace_root().join(LANGUAGE_SOURCES), &out).unwrap();
        assert!(out.join("en.lang").is_file());
        assert!(!out.join("languages.txt").exists());
        std::fs::remove_dir_all(&dir).unwrap();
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
        let command = build_command(&env, "/cache", "dev", &build_args("dev", &[]));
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
    fn local_paths_are_remapped_to_short_names() {
        let roots = [
            (PathBuf::from("/home/u"), "home"),
            (PathBuf::from("/home/u/.cargo"), "cargo"),
            (PathBuf::from("/home/u/dev/sandfight"), "sandfight"),
        ];
        assert_eq!(
            rustflags_config(&roots, &[]),
            "target.wasm32-unknown-emscripten.rustflags=['--remap-path-prefix=/home/u=home', '--remap-path-prefix=/home/u/.cargo=cargo', '--remap-path-prefix=/home/u/dev/sandfight=sandfight']"
        );
    }

    #[test]
    fn the_repository_root_is_remapped_last() {
        let roots = local_roots();
        assert_eq!(roots.last().map(|(_, name)| *name), Some("sandfight"));
    }

    #[test]
    fn the_web_build_carries_the_remapping() {
        let command = build_command(&HashMap::new(), "/cache", "dev", &build_args("dev", &[]));
        let args: Vec<String> = command
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        let at = args.iter().position(|arg| arg == "--config").unwrap();
        assert_eq!(args[at + 1], rustflags_config(&local_roots(), &[]));
    }

    #[test]
    fn release_rebuilds_a_compact_std() {
        let variable = |command: &Command, name: &str| {
            command
                .get_envs()
                .find(|(key, _)| *key == name)
                .and_then(|(_, value)| value.map(|value| value.to_owned()))
        };
        let described = |profile: &str| {
            let command = build_command(
                &HashMap::new(),
                "/cache",
                profile,
                &build_args(profile, &[]),
            );
            let args: Vec<String> = command
                .get_args()
                .map(|arg| arg.to_string_lossy().into_owned())
                .collect();
            let bootstrap = variable(&command, "RUSTC_BOOTSTRAP");
            let c_flags = variable(&command, "EMCC_CFLAGS");
            (args, bootstrap, c_flags)
        };
        let pair = |args: &[String], value: &str| {
            args.windows(2)
                .any(|pair| pair[0] == "-Z" && pair[1] == value)
        };

        let (args, bootstrap, c_flags) = described("web");
        assert!(pair(&args, "build-std=std,panic_abort"), "{args:?}");
        assert!(
            pair(&args, "build-std-features=optimize_for_size"),
            "{args:?}"
        );
        assert_eq!(bootstrap, Some("1".into()));
        assert_eq!(c_flags, Some("-Oz".into()));
        let config = args.last().unwrap();
        for flag in [
            "'-Zunstable-options'",
            "'-Cpanic=immediate-abort'",
            "'--cfg', 'sha2_backend_soft=\"compact\"'",
            "--remap-path-prefix",
        ] {
            assert!(config.contains(flag), "{flag}: {config}");
        }

        for profile in ["dev", "profile"] {
            let (args, bootstrap, c_flags) = described(profile);
            let line = args.join(" ");
            assert!(!line.contains("build-std"), "{line}");
            assert!(!line.contains("immediate-abort"), "{line}");
            assert!(!line.contains("-Zunstable-options"), "{line}");
            assert!(!line.contains("sha2_backend_soft"), "{line}");
            assert_eq!(bootstrap, None, "{profile}");
            assert_eq!(c_flags, None, "{profile}");
        }
    }

    #[test]
    fn the_c_objects_are_rebuilt_when_their_flags_change() {
        let dir = crate::test_dir("sf-xtask-c-flags-test");
        let stamp = c_flags_stamp(&dir);
        assert!(c_objects_are_stale(&stamp));
        record_c_flags(&stamp).unwrap();
        assert!(!c_objects_are_stale(&stamp));
        std::fs::write(&stamp, "-O3").unwrap();
        assert!(c_objects_are_stale(&stamp));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn only_the_c_library_of_the_web_release_is_cleaned() {
        let args: Vec<String> = clean_c_objects_command()
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            args,
            [
                "clean",
                "-p",
                "raylib-sys",
                "--target",
                "wasm32-unknown-emscripten",
                "--profile",
                "web"
            ]
        );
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
