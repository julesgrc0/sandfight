use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};
use serde_json::Value;

use crate::mobile::{target_dir, version_code};
use crate::run::{cargo, run_step, workspace_root};
use crate::shipped;

pub const SDL_VERSION: &str = "3.4.22";
pub const SDL_SHA256: &str = "9f5e89a9280b25ed82fc74f647d56fc75e5aac10da3e79851db43c9725365231";
pub const DEPLOYMENT_TARGET: &str = "16.0";

const APPLICATION: &str = "Sand Fight.app";
const PACKAGE: &str = "sandfight-ios-unsigned.ipa";
const RAYLIB_SOURCES: [&str; 7] = [
    "raudio.c",
    "rcore.c",
    "rmodels.c",
    "rshapes.c",
    "rtext.c",
    "rtextures.c",
    "utils_log.c",
];
const RAYLIB_DEFINES: [&str; 6] = [
    "-DPLATFORM_DESKTOP_SDL",
    "-DGRAPHICS_API_OPENGL_ES3",
    "-DUSING_SDL3_PROJECT",
    "-DGLES_SILENCE_DEPRECATION",
    "-DglBindFramebuffer=sf_bind_framebuffer",
    "-DglBindRenderbuffer=sf_bind_renderbuffer",
];
const FRAMEWORKS: [&str; 10] = [
    "AVFoundation",
    "AudioToolbox",
    "CoreAudio",
    "CoreBluetooth",
    "CoreFoundation",
    "CoreGraphics",
    "Foundation",
    "OpenGLES",
    "QuartzCore",
    "UIKit",
];

pub struct Sdk {
    pub name: &'static str,
    pub target: &'static str,
    pub minimum: &'static str,
    pub slice: &'static str,
    pub platform: &'static str,
}

pub const DEVICE: Sdk = Sdk {
    name: "iphoneos",
    target: "aarch64-apple-ios",
    minimum: "-mios-version-min=",
    slice: "ios-arm64",
    platform: "iPhoneOS",
};

pub const SIMULATOR: Sdk = Sdk {
    name: "iphonesimulator",
    target: "aarch64-apple-ios-sim",
    minimum: "-mios-simulator-version-min=",
    slice: "ios-arm64_x86_64-simulator",
    platform: "iPhoneSimulator",
};

pub struct Raylib {
    pub package: PathBuf,
    pub sources: PathBuf,
    pub defines: Vec<String>,
}

fn text(path: &Path) -> String {
    path.display().to_string()
}

fn strings(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| word.to_string()).collect()
}

pub fn raylib_from_metadata(metadata: &str) -> Result<Raylib> {
    let metadata: Value = serde_json::from_str(metadata).context("métadonnées cargo illisibles")?;
    let package = metadata["packages"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|package| package["name"] == "raylib-sys")
        .context("raylib-sys absent des métadonnées cargo")?;
    let manifest = package["manifest_path"]
        .as_str()
        .context("manifeste de raylib-sys inconnu")?;
    let enabled = metadata["resolve"]["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|node| node["id"] == package["id"])
        .and_then(|node| node["features"].as_array())
        .context("options de raylib-sys inconnues")?;
    let mut defines: Vec<String> = package["features"]
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(name, _)| name.starts_with("SUPPORT_"))
        .map(|(name, _)| {
            let value = u8::from(enabled.iter().any(|feature| feature == name));
            format!("-D{name}={value}")
        })
        .collect();
    defines.sort();
    let package = Path::new(manifest)
        .parent()
        .context("manifeste de raylib-sys inconnu")?
        .to_path_buf();
    let sources = package.join("raylib").join("src");
    Ok(Raylib {
        package,
        sources,
        defines,
    })
}

pub fn compile_args(
    raylib: &Raylib,
    source: &str,
    includes: &[PathBuf],
    object: &Path,
) -> Vec<String> {
    let mut args = strings(&[
        "-c",
        "-O2",
        "-fno-strict-aliasing",
        "-Werror=implicit-function-declaration",
        "-ferror-limit=0",
    ]);
    args.extend(strings(&RAYLIB_DEFINES));
    args.extend(raylib.defines.iter().cloned());
    args.push(format!("-I{}", text(&raylib.sources)));
    args.extend(includes.iter().map(|path| format!("-I{}", text(path))));
    args.push("-o".to_string());
    args.push(text(object));
    if source == "rcore.c" {
        args.extend(strings(&[
            "-DRAYMATH_STATIC_INLINE",
            "-include",
            "raylib.h",
            "-include",
            "raymath.h",
        ]));
    }
    if source == "raudio.c" {
        args.extend(strings(&["-DMA_NO_RUNTIME_LINKING", "-x", "objective-c"]));
    }
    let directory = if source == "utils_log.c" {
        raylib.package.join("binding")
    } else {
        raylib.sources.clone()
    };
    args.push(text(&directory.join(source)));
    args
}

pub fn bindgen_args(raylib: &Raylib, sysroot: &str) -> String {
    let headers = [
        raylib.package.join("binding/raygui.h"),
        raylib.sources.join("rcamera.h"),
        raylib.package.join("binding/utils_log.h"),
    ];
    let mut args = format!("-isysroot \"{}\"", sysroot.trim());
    for header in headers {
        args.push_str(&format!(" -include \"{}\"", text(&header)));
    }
    args
}

pub fn compiler_args(sdk: &Sdk) -> Vec<String> {
    let mut args = strings(&["--sdk", sdk.name, "clang", "-arch", "arm64"]);
    args.push(format!("{}{DEPLOYMENT_TARGET}", sdk.minimum));
    args
}

pub fn archive_args(sdk: &Sdk, library: &Path, objects: &[PathBuf]) -> Vec<String> {
    let mut args = strings(&["--sdk", sdk.name, "ar", "crs"]);
    args.push(text(library));
    args.extend(objects.iter().map(|object| text(object)));
    args
}

pub fn download_args(file: &Path) -> Vec<String> {
    let mut args = strings(&[
        "--fail",
        "--location",
        "--silent",
        "--show-error",
        "--output",
    ]);
    args.push(text(file));
    args.push(format!(
        "https://github.com/libsdl-org/SDL/releases/download/release-{SDL_VERSION}/SDL3-{SDL_VERSION}.dmg"
    ));
    args
}

pub fn verify_digest(output: &str, expected: &str) -> Result<()> {
    let found = output.split_whitespace().next().unwrap_or_default();
    if found != expected {
        bail!("somme SHA-256 inattendue pour SDL3 : {found} au lieu de {expected}");
    }
    Ok(())
}

pub fn attach_args(image: &Path, mount: &Path) -> Vec<String> {
    let mut args = strings(&["attach", "-nobrowse", "-readonly", "-mountpoint"]);
    args.push(text(mount));
    args.push(text(image));
    args
}

pub fn build_args(sdk: &Sdk, release: bool) -> Vec<String> {
    let mut args = strings(&[
        "build",
        "-p",
        "sf-mobile",
        "--bin",
        "sandfight-mobile",
        "--target",
        sdk.target,
    ]);
    if release {
        args.push("--release".to_string());
    }
    args
}

pub fn rustflags(library_directory: &Path, slice: &Path) -> String {
    let mut flags = vec![
        "-L".to_string(),
        format!("native={}", text(library_directory)),
        "-L".to_string(),
        format!("framework={}", text(slice)),
    ];
    for framework in FRAMEWORKS {
        flags.extend([
            "-C".to_string(),
            "link-arg=-framework".to_string(),
            "-C".to_string(),
            format!("link-arg={framework}"),
        ]);
    }
    flags.extend(strings(&[
        "-C",
        "link-arg=-lobjc",
        "-C",
        "link-arg=-Wl,-rpath,@executable_path/Frameworks",
    ]));
    flags.join("\u{1f}")
}

pub fn info_plist(template: &str, version: &str, sdk: &Sdk) -> Result<String> {
    let build = version_code(version)?.to_string();
    Ok(template
        .replace("__VERSION__", version)
        .replace("__BUILD__", &build)
        .replace("__PLATFORM__", sdk.platform))
}

pub fn actool_args(sdk: &Sdk, catalog: &Path, app: &Path, partial: &Path) -> Vec<String> {
    let mut args = strings(&["actool"]);
    args.push(text(catalog));
    args.push("--compile".to_string());
    args.push(text(app));
    args.extend(strings(&[
        "--platform",
        sdk.name,
        "--minimum-deployment-target",
        DEPLOYMENT_TARGET,
        "--app-icon",
        "AppIcon",
        "--target-device",
        "iphone",
        "--target-device",
        "ipad",
        "--output-partial-info-plist",
    ]));
    args.push(text(partial));
    args
}

pub fn codesign_args(path: &Path) -> Vec<String> {
    let mut args = strings(&["--force", "--sign", "-", "--timestamp=none"]);
    args.push(text(path));
    args
}

pub fn package_args(package: &Path) -> Vec<String> {
    let mut args = strings(&["-c", "-k", "--sequesterRsrc", "--keepParent", "Payload"]);
    args.push(text(package));
    args
}

pub fn require_macos(host: &str) -> Result<()> {
    if host != "macos" {
        bail!("cargo xtask mobile ios demande macOS avec Xcode (système actuel : {host})");
    }
    Ok(())
}

fn output(command: &mut Command, label: &str) -> Result<String> {
    let result = command
        .output()
        .with_context(|| format!("impossible de lancer : {label}"))?;
    if !result.status.success() {
        bail!(
            "échec : {label} ({}) {}",
            result.status,
            String::from_utf8_lossy(&result.stderr)
        );
    }
    String::from_utf8(result.stdout).with_context(|| format!("sortie illisible : {label}"))
}

fn tool(program: &str, args: Vec<String>, label: &str) -> Result<()> {
    run_step(Command::new(program).args(args), label)
}

fn create(directory: &Path) -> Result<()> {
    std::fs::create_dir_all(directory)
        .with_context(|| format!("création de {}", directory.display()))
}

fn remove_tree(directory: &Path) -> Result<()> {
    if directory.exists() {
        std::fs::remove_dir_all(directory)
            .with_context(|| format!("suppression de {}", directory.display()))?;
    }
    Ok(())
}

fn fresh(directory: &Path) -> Result<()> {
    remove_tree(directory)?;
    create(directory)
}

fn copy_file(from: &Path, to: &Path) -> Result<()> {
    std::fs::copy(from, to)
        .with_context(|| format!("copie de {} vers {}", from.display(), to.display()))?;
    Ok(())
}

fn copy_tree(from: &Path, to: &Path) -> Result<()> {
    tool(
        "cp",
        vec!["-R".to_string(), text(from), text(to)],
        "copie d'un dossier",
    )
}

fn sdl_framework(directory: &Path) -> Result<PathBuf> {
    create(directory)?;
    let image = directory.join(format!("SDL3-{SDL_VERSION}.dmg"));
    if !image.is_file() {
        let partial = directory.join("download");
        tool("curl", download_args(&partial), "téléchargement de SDL3")?;
        std::fs::rename(&partial, &image)
            .with_context(|| format!("renommage vers {}", image.display()))?;
    }
    let digest = output(
        Command::new("shasum").args(["-a", "256"]).arg(&image),
        "somme de SDL3",
    )?;
    if let Err(error) = verify_digest(&digest, SDL_SHA256) {
        std::fs::remove_file(&image)
            .with_context(|| format!("suppression de {}", image.display()))?;
        return Err(error);
    }
    let framework = directory.join("SDL3.xcframework");
    remove_tree(&framework)?;
    let mount = directory.join("mount");
    create(&mount)?;
    tool("hdiutil", attach_args(&image, &mount), "ouverture de SDL3")?;
    let copied = copy_tree(&mount.join("SDL3.xcframework"), &framework);
    tool(
        "hdiutil",
        vec!["detach".to_string(), text(&mount)],
        "fermeture de SDL3",
    )?;
    copied?;
    Ok(framework)
}

fn raylib_sources(sdk: &Sdk) -> Result<Raylib> {
    let metadata = output(
        cargo().args([
            "metadata",
            "--format-version",
            "1",
            "--filter-platform",
            sdk.target,
        ]),
        "métadonnées cargo",
    )?;
    raylib_from_metadata(&metadata)
}

fn compile_all(sources: &[&str], mut compile: impl FnMut(&str) -> Result<()>) -> Result<()> {
    let mut failed = Vec::new();
    for source in sources {
        if let Err(error) = compile(source) {
            eprintln!("{error:#}");
            failed.push(*source);
        }
    }
    if !failed.is_empty() {
        bail!("compilation échouée : {}", failed.join(", "));
    }
    Ok(())
}

fn raylib_library(sdk: &Sdk, raylib: &Raylib, slice: &Path, directory: &Path) -> Result<()> {
    fresh(directory)?;
    let includes = [workspace_root().join("mobile/ios/include")];
    let mut objects = Vec::new();
    compile_all(&RAYLIB_SOURCES, |source| {
        let object = directory.join(source).with_extension("o");
        let mut args = compiler_args(sdk);
        args.push(format!("-F{}", text(slice)));
        args.extend(compile_args(raylib, source, &includes, &object));
        objects.push(object);
        tool("xcrun", args, &format!("compilation de {source}"))
    })?;
    let library = directory.join("libraylib.a");
    tool(
        "xcrun",
        archive_args(sdk, &library, &objects),
        "bibliothèque raylib",
    )
}

fn binary(
    sdk: &Sdk,
    release: bool,
    raylib: &Raylib,
    library: &Path,
    slice: &Path,
) -> Result<PathBuf> {
    let sysroot = output(
        Command::new("xcrun").args(["--sdk", sdk.name, "--show-sdk-path"]),
        "chemin du SDK",
    )?;
    let variable = sdk.target.replace('-', "_");
    let mut command = cargo();
    command
        .env("IPHONEOS_DEPLOYMENT_TARGET", DEPLOYMENT_TARGET)
        .env("CARGO_ENCODED_RUSTFLAGS", rustflags(library, slice))
        .env(
            format!("BINDGEN_EXTRA_CLANG_ARGS_{variable}"),
            bindgen_args(raylib, &sysroot),
        )
        .args(build_args(sdk, release));
    run_step(&mut command, "application iOS")?;
    let profile = if release { "release" } else { "debug" };
    let binary = target_dir()
        .join(sdk.target)
        .join(profile)
        .join("sandfight-mobile");
    if release {
        shipped::refuse_dev_tools(&binary)?;
    }
    Ok(binary)
}

fn icons(sdk: &Sdk, directory: &Path, app: &Path) -> Result<()> {
    let root = workspace_root();
    let source = root.join("mobile/ios/Assets.xcassets");
    let catalog = directory.join("Assets.xcassets");
    fresh(&catalog)?;
    let set = catalog.join("AppIcon.appiconset");
    create(&set)?;
    copy_file(
        &source.join("Contents.json"),
        &catalog.join("Contents.json"),
    )?;
    copy_file(
        &source.join("AppIcon.appiconset/Contents.json"),
        &set.join("Contents.json"),
    )?;
    let mut resize = Command::new("sips");
    resize
        .args(["-z", "1024", "1024"])
        .arg(root.join("web/static/icon-512.png"))
        .arg("--out")
        .arg(set.join("icon.png"));
    run_step(&mut resize, "icône")?;
    let partial = directory.join("icons.plist");
    tool(
        "xcrun",
        actool_args(sdk, &catalog, app, &partial),
        "catalogue d'icônes",
    )?;
    let mut merge = Command::new("/usr/libexec/PlistBuddy");
    merge
        .arg("-c")
        .arg(format!("Merge \"{}\"", text(&partial)))
        .arg(app.join("Info.plist"));
    run_step(&mut merge, "liste de propriétés des icônes")
}

fn assemble(sdk: &Sdk, directory: &Path, binary: &Path, slice: &Path) -> Result<PathBuf> {
    let app = directory.join(APPLICATION);
    fresh(&app)?;
    copy_file(binary, &app.join("sandfight"))?;
    let template = workspace_root().join("mobile/ios/Info.plist");
    let template = std::fs::read_to_string(&template)
        .with_context(|| format!("lecture de {}", template.display()))?;
    let plist = info_plist(&template, env!("CARGO_PKG_VERSION"), sdk)?;
    std::fs::write(app.join("Info.plist"), plist).context("écriture de Info.plist")?;
    let frameworks = app.join("Frameworks");
    create(&frameworks)?;
    copy_tree(
        &slice.join("SDL3.framework"),
        &frameworks.join("SDL3.framework"),
    )?;
    icons(sdk, directory, &app)?;
    Ok(app)
}

fn package(directory: &Path, app: &Path) -> Result<PathBuf> {
    let staging = directory.join("ipa");
    let payload = staging.join("Payload");
    fresh(&staging)?;
    create(&payload)?;
    copy_tree(app, &payload.join(APPLICATION))?;
    let dist = target_dir().join("dist");
    create(&dist)?;
    let package = dist.join(PACKAGE);
    if package.exists() {
        std::fs::remove_file(&package)
            .with_context(|| format!("suppression de {}", package.display()))?;
    }
    run_step(
        Command::new("ditto")
            .current_dir(&staging)
            .args(package_args(&package)),
        "paquet ipa",
    )?;
    Ok(package)
}

pub fn ios(simulator: bool, release: bool) -> Result<()> {
    require_macos(std::env::consts::OS)?;
    let sdk = if simulator { &SIMULATOR } else { &DEVICE };
    let base = target_dir().join("ios");
    let slice = sdl_framework(&base.join(format!("sdl-{SDL_VERSION}")))?.join(sdk.slice);
    let directory = base.join(sdk.name);
    let library = directory.join("raylib");
    let raylib = raylib_sources(sdk)?;
    raylib_library(sdk, &raylib, &slice, &library)?;
    let binary = binary(sdk, release, &raylib, &library, &slice)?;
    let app = assemble(sdk, &directory, &binary, &slice)?;
    if simulator {
        tool(
            "codesign",
            codesign_args(&app.join("Frameworks/SDL3.framework")),
            "signature de SDL3",
        )?;
        tool(
            "codesign",
            codesign_args(&app),
            "signature de l'application",
        )?;
        println!("{}", app.display());
    } else {
        let package = package(&directory, &app)?;
        let bytes = std::fs::metadata(&package)?.len();
        println!("{} : {bytes} octets", package.display());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEMPLATE: &str = include_str!("../../../mobile/ios/Info.plist");

    fn metadata() -> String {
        r#"{
            "packages": [{
                "id": "registry#raylib-sys@6.0.0",
                "name": "raylib-sys",
                "manifest_path": "/registry/raylib-sys-6.0.0/Cargo.toml",
                "features": {
                    "SUPPORT_TRACELOG": [],
                    "SUPPORT_BUSY_WAIT_LOOP": [],
                    "nobuild": []
                }
            }],
            "resolve": {"nodes": [{
                "id": "registry#raylib-sys@6.0.0",
                "features": ["SUPPORT_TRACELOG", "nobuild"]
            }]}
        }"#
        .to_string()
    }

    fn in_crate(parts: &[&str]) -> String {
        let package = PathBuf::from("/registry/raylib-sys-6.0.0");
        text(&parts.iter().fold(package, |path, part| path.join(part)))
    }

    fn contains(args: &[String], expected: &[&str]) -> bool {
        args.windows(expected.len())
            .any(|window| window.iter().zip(expected).all(|(a, b)| a == b))
    }

    #[test]
    fn the_sdl_release_is_pinned() {
        assert_eq!(SDL_VERSION, "3.4.22");
        assert_eq!(
            SDL_SHA256,
            "9f5e89a9280b25ed82fc74f647d56fc75e5aac10da3e79851db43c9725365231"
        );
        let args = download_args(Path::new("/t/sdl.dmg"));
        assert!(contains(&args, &["--fail", "--location"]));
        assert!(contains(&args, &["--output", "/t/sdl.dmg"]));
        assert_eq!(
            args.last().unwrap(),
            "https://github.com/libsdl-org/SDL/releases/download/release-3.4.22/SDL3-3.4.22.dmg"
        );
    }

    #[test]
    fn a_download_with_another_digest_is_refused() {
        let expected = "ab".repeat(32);
        assert!(verify_digest(&format!("{expected}  sdl.dmg\n"), &expected).is_ok());
        assert!(verify_digest(&format!("{}  sdl.dmg\n", "cd".repeat(32)), &expected).is_err());
        assert!(verify_digest("", &expected).is_err());
    }

    #[test]
    fn the_simulator_and_the_phone_are_built_apart() {
        assert_eq!(DEVICE.target, "aarch64-apple-ios");
        assert_eq!(SIMULATOR.target, "aarch64-apple-ios-sim");
        assert_eq!(
            compiler_args(&DEVICE),
            [
                "--sdk",
                "iphoneos",
                "clang",
                "-arch",
                "arm64",
                "-mios-version-min=16.0"
            ]
        );
        assert_eq!(
            compiler_args(&SIMULATOR)[5],
            "-mios-simulator-version-min=16.0"
        );
        assert_eq!(DEVICE.slice, "ios-arm64");
        assert_eq!(SIMULATOR.slice, "ios-arm64_x86_64-simulator");
    }

    #[test]
    fn raylib_gets_the_options_of_the_crate() {
        let raylib = raylib_from_metadata(&metadata()).unwrap();
        assert_eq!(
            raylib.sources,
            Path::new("/registry/raylib-sys-6.0.0/raylib/src")
        );
        assert_eq!(
            raylib.defines,
            ["-DSUPPORT_BUSY_WAIT_LOOP=0", "-DSUPPORT_TRACELOG=1"]
        );
        assert!(raylib_from_metadata(r#"{"packages":[],"resolve":{"nodes":[]}}"#).is_err());
    }

    #[test]
    fn raylib_is_compiled_for_sdl_and_es3() {
        let raylib = raylib_from_metadata(&metadata()).unwrap();
        let includes = [PathBuf::from("/repo/mobile/ios/include")];
        let args = compile_args(&raylib, "rcore.c", &includes, Path::new("/o/rcore.o"));
        for flag in [
            "-DPLATFORM_DESKTOP_SDL",
            "-DGRAPHICS_API_OPENGL_ES3",
            "-DUSING_SDL3_PROJECT",
            "-DSUPPORT_TRACELOG=1",
            "-DglBindFramebuffer=sf_bind_framebuffer",
            "-DglBindRenderbuffer=sf_bind_renderbuffer",
            "-I/repo/mobile/ios/include",
        ] {
            assert!(args.iter().any(|arg| arg == flag), "{flag}");
        }
        assert!(contains(&args, &["-o", "/o/rcore.o"]));
        assert_eq!(args.last(), Some(&in_crate(&["raylib", "src", "rcore.c"])));
        assert!(!args.iter().any(|arg| arg == "objective-c"));
        let audio = compile_args(&raylib, "raudio.c", &includes, Path::new("/o/raudio.o"));
        assert!(contains(&audio, &["-x", "objective-c"]));
        assert!(audio.iter().any(|arg| arg == "-DMA_NO_RUNTIME_LINKING"));
    }

    #[test]
    fn only_the_crate_provides_the_vector_math_symbols() {
        let raylib = raylib_from_metadata(&metadata()).unwrap();
        let core = compile_args(&raylib, "rcore.c", &[], Path::new("/o/rcore.o"));
        assert!(contains(
            &core,
            &[
                "-DRAYMATH_STATIC_INLINE",
                "-include",
                "raylib.h",
                "-include",
                "raymath.h"
            ]
        ));
        let models = compile_args(&raylib, "rmodels.c", &[], Path::new("/o/rmodels.o"));
        assert!(!models.iter().any(|arg| arg == "-DRAYMATH_STATIC_INLINE"));
    }

    #[test]
    fn the_bindings_see_what_the_prebuilt_header_leaves_out() {
        let raylib = raylib_from_metadata(&metadata()).unwrap();
        assert_eq!(
            bindgen_args(&raylib, "/SDKs/iPhoneOS.sdk\n"),
            format!(
                "-isysroot \"/SDKs/iPhoneOS.sdk\" -include \"{}\" -include \"{}\" -include \"{}\"",
                in_crate(&["binding/raygui.h"]),
                in_crate(&["raylib", "src", "rcamera.h"]),
                in_crate(&["binding/utils_log.h"]),
            )
        );
        let log = compile_args(&raylib, "utils_log.c", &[], Path::new("/o/utils_log.o"));
        assert_eq!(log.last(), Some(&in_crate(&["binding", "utils_log.c"])));
        assert!(RAYLIB_SOURCES.contains(&"utils_log.c"));
    }

    #[test]
    fn every_source_is_compiled_before_failing() {
        let mut seen = Vec::new();
        let error = compile_all(&["a.c", "b.c", "c.c", "d.c"], |source| {
            seen.push(source.to_string());
            if source == "b.c" || source == "d.c" {
                bail!("échec");
            }
            Ok(())
        })
        .unwrap_err();
        assert_eq!(seen, ["a.c", "b.c", "c.c", "d.c"]);
        assert_eq!(error.to_string(), "compilation échouée : b.c, d.c");
        assert!(compile_all(&["a.c"], |_| Ok(())).is_ok());
    }

    #[test]
    fn the_compiler_reports_every_error() {
        let raylib = raylib_from_metadata(&metadata()).unwrap();
        for source in RAYLIB_SOURCES {
            let args = compile_args(&raylib, source, &[], Path::new("/o/x.o"));
            assert!(args.contains(&"-ferror-limit=0".to_string()), "{source}");
        }
    }

    #[test]
    fn apple_is_told_why_the_game_uses_bluetooth() {
        let reason = "<key>NSBluetoothAlwaysUsageDescription</key>\n\t<string>Sand Fight utilise le Bluetooth pour jouer avec les appareils proches sans internet.</string>";
        let desktop = include_str!("../../../crates/sf-app/macos/Info.plist");
        for plist in [TEMPLATE, desktop] {
            assert!(plist.contains(reason));
            assert!(plist.contains("<key>CFBundleIdentifier</key>"));
            assert!(plist.contains("<key>CFBundleName</key>"));
        }
        assert!(FRAMEWORKS.contains(&"CoreBluetooth"));
    }

    #[test]
    fn the_names_apple_leaves_out_are_defined() {
        let shim = include_str!("../../../mobile/ios/include/GLES2/gl2ext.h");
        for (name, value) in [
            ("GL_DEPTH_COMPONENT24_OES", "0x81A6"),
            ("GL_DEPTH_COMPONENT32_OES", "0x81A7"),
            ("GL_RED_EXT", "0x1903"),
            ("GL_R32F_EXT", "0x822E"),
            ("GL_RGB32F_EXT", "0x8815"),
            ("GL_RGBA32F_EXT", "0x8814"),
        ] {
            let definition = format!("#ifndef {name}\n#define {name} {value}\n#endif");
            assert!(shim.contains(&definition), "{name}");
        }
    }

    #[test]
    fn the_objects_become_one_library() {
        assert_eq!(
            archive_args(
                &SIMULATOR,
                Path::new("/o/libraylib.a"),
                &[PathBuf::from("/o/a.o"), PathBuf::from("/o/b.o")]
            ),
            [
                "--sdk",
                "iphonesimulator",
                "ar",
                "crs",
                "/o/libraylib.a",
                "/o/a.o",
                "/o/b.o"
            ]
        );
    }

    #[test]
    fn the_game_links_the_library_and_the_frameworks() {
        let flags = rustflags(Path::new("/o"), Path::new("/sdl/ios-arm64"));
        let flags: Vec<&str> = flags.split('\u{1f}').collect();
        for flag in [
            "native=/o",
            "framework=/sdl/ios-arm64",
            "link-arg=OpenGLES",
            "link-arg=UIKit",
            "link-arg=AVFoundation",
            "link-arg=AudioToolbox",
            "link-arg=-lobjc",
            "link-arg=-Wl,-rpath,@executable_path/Frameworks",
        ] {
            assert!(flags.contains(&flag), "{flag}");
        }
        assert_eq!(
            build_args(&DEVICE, true),
            [
                "build",
                "-p",
                "sf-mobile",
                "--bin",
                "sandfight-mobile",
                "--target",
                "aarch64-apple-ios",
                "--release"
            ]
        );
    }

    #[test]
    fn the_property_list_describes_the_application() {
        let plist = info_plist(TEMPLATE, "1.2.3", &SIMULATOR).unwrap();
        let value = |key: &str| {
            let after = plist
                .split_once(&format!("<key>{key}</key>"))
                .unwrap_or_else(|| panic!("{key}"))
                .1;
            after
                .trim_start()
                .lines()
                .next()
                .unwrap()
                .trim()
                .to_string()
        };
        assert_eq!(
            value("CFBundleIdentifier"),
            "<string>julesgrc0.sandfight.game</string>"
        );
        assert_eq!(value("CFBundleDisplayName"), "<string>Sand Fight</string>");
        assert_eq!(value("CFBundleExecutable"), "<string>sandfight</string>");
        assert_eq!(
            value("CFBundleShortVersionString"),
            "<string>1.2.3</string>"
        );
        assert_eq!(value("CFBundleVersion"), "<string>10203</string>");
        assert_eq!(value("MinimumOSVersion"), "<string>16.0</string>");
        assert_eq!(value("UILaunchScreen"), "<dict/>");
        assert_eq!(value("UIStatusBarHidden"), "<true/>");
        assert!(value("NSLocalNetworkUsageDescription").contains("réseau local"));
        assert!(plist.contains("<string>iPhoneSimulator</string>"));
        assert!(plist.contains("<string>sf</string>"));
        assert!(!plist.contains("Portrait"));
        assert!(!plist.contains("__"));
        assert!(info_plist(TEMPLATE, "1.2", &DEVICE).is_err());
    }

    #[test]
    fn apple_tools_get_their_arguments() {
        assert!(contains(
            &attach_args(Path::new("/t/sdl.dmg"), Path::new("/t/mount")),
            &["-mountpoint", "/t/mount", "/t/sdl.dmg"]
        ));
        let args = actool_args(
            &DEVICE,
            Path::new("/t/Assets.xcassets"),
            Path::new("/t/Sand Fight.app"),
            Path::new("/t/icons.plist"),
        );
        assert!(contains(&args, &["actool", "/t/Assets.xcassets"]));
        assert!(contains(&args, &["--compile", "/t/Sand Fight.app"]));
        assert!(contains(&args, &["--platform", "iphoneos"]));
        assert!(contains(&args, &["--app-icon", "AppIcon"]));
        assert!(contains(&args, &["--target-device", "ipad"]));
        assert!(contains(
            &args,
            &["--output-partial-info-plist", "/t/icons.plist"]
        ));
        assert_eq!(
            codesign_args(Path::new("/t/Sand Fight.app")),
            [
                "--force",
                "--sign",
                "-",
                "--timestamp=none",
                "/t/Sand Fight.app"
            ]
        );
        assert!(contains(
            &package_args(Path::new("/d/sandfight-ios-unsigned.ipa")),
            &["--keepParent", "Payload", "/d/sandfight-ios-unsigned.ipa"]
        ));
    }

    #[test]
    fn other_systems_are_told_why() {
        assert!(require_macos("macos").is_ok());
        let message = require_macos("linux").unwrap_err().to_string();
        assert!(message.contains("macOS"));
        assert!(message.contains("Xcode"));
    }
}
