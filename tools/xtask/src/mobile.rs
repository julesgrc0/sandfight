use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};

use crate::run::{cargo, run_step, workspace_root};
use crate::shipped;

pub const API_LEVEL: u32 = 26;

pub struct Abi {
    pub target: &'static str,
    pub directory: &'static str,
    pub clang: &'static str,
}

pub const ABIS: [Abi; 3] = [
    Abi {
        target: "aarch64-linux-android",
        directory: "arm64-v8a",
        clang: "aarch64-linux-android",
    },
    Abi {
        target: "armv7-linux-androideabi",
        directory: "armeabi-v7a",
        clang: "armv7a-linux-androideabi",
    },
    Abi {
        target: "x86_64-linux-android",
        directory: "x86_64",
        clang: "x86_64-linux-android",
    },
];

fn version_key(name: &str) -> Option<Vec<u64>> {
    name.split('.').map(|part| part.parse().ok()).collect()
}

pub fn newest_version<'a>(names: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    names
        .into_iter()
        .filter_map(|name| version_key(name).map(|key| (key, name)))
        .max()
        .map(|(_, name)| name)
}

pub fn target_env(tools: &Path, abi: &Abi, windows: bool) -> Vec<(String, String)> {
    let script = if windows { ".cmd" } else { "" };
    let compiler = |name: &str| {
        tools
            .join("bin")
            .join(format!("{}{API_LEVEL}-{name}{script}", abi.clang))
            .display()
            .to_string()
    };
    let variable = abi.target.replace('-', "_");
    let linker = format!("CARGO_TARGET_{}_LINKER", variable.to_uppercase());
    let archiver = tools.join("bin").join("llvm-ar").display().to_string();
    let bindgen = format!(
        "--sysroot={} --target={}{API_LEVEL}",
        tools.join("sysroot").display(),
        abi.clang
    );
    vec![
        (linker, compiler("clang")),
        (format!("CC_{variable}"), compiler("clang")),
        (format!("CXX_{variable}"), compiler("clang++")),
        (format!("AR_{variable}"), archiver),
        (format!("BINDGEN_EXTRA_CLANG_ARGS_{variable}"), bindgen),
    ]
}

pub fn build_args(abi: &Abi, release: bool) -> Vec<&'static str> {
    let mut args = vec!["build", "-p", "sf-mobile", "--lib", "--target", abi.target];
    if release {
        args.push("--release");
    }
    args
}

pub fn library_path(root: &Path, abi: &Abi) -> PathBuf {
    root.join("mobile/android/app/src/main/jniLibs")
        .join(abi.directory)
        .join("libsandfight.so")
}

pub fn toolchain_shim(ndk: &Path) -> String {
    let toolchain = ndk.join("build/cmake/android.toolchain.cmake");
    let toolchain = toolchain.display().to_string().replace('\\', "/");
    format!(
        "set(ANDROID_PLATFORM android-{API_LEVEL})\nset(CMAKE_SYSTEM_VERSION {API_LEVEL})\ninclude(\"{toolchain}\")\n"
    )
}

fn write_shim(ndk: &Path) -> Result<PathBuf> {
    let shim = target_dir().join("android-ndk");
    let directory = shim.join("build/cmake");
    std::fs::create_dir_all(&directory)
        .with_context(|| format!("création de {}", directory.display()))?;
    let file = directory.join("android.toolchain.cmake");
    std::fs::write(&file, toolchain_shim(ndk))
        .with_context(|| format!("écriture de {}", file.display()))?;
    Ok(shim)
}

fn find_ndk() -> Result<PathBuf> {
    if let Some(ndk) = std::env::var_os("ANDROID_NDK_HOME") {
        return Ok(PathBuf::from(ndk));
    }
    let sdk = std::env::var_os("ANDROID_HOME")
        .context("NDK introuvable : définissez ANDROID_NDK_HOME ou ANDROID_HOME")?;
    let versions = PathBuf::from(sdk).join("ndk");
    let missing = || format!("aucun NDK dans {}", versions.display());
    let names: Vec<String> = std::fs::read_dir(&versions)
        .with_context(missing)?
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .collect();
    let newest = newest_version(names.iter().map(String::as_str)).with_context(missing)?;
    Ok(versions.join(newest))
}

fn host_tag() -> &'static str {
    if cfg!(target_os = "macos") {
        "darwin-x86_64"
    } else if cfg!(windows) {
        "windows-x86_64"
    } else {
        "linux-x86_64"
    }
}

pub fn target_dir() -> PathBuf {
    std::env::var_os("CARGO_TARGET_DIR").map_or_else(
        || workspace_root().join("target"),
        |directory| workspace_root().join(directory),
    )
}

pub fn android_libs(release: bool) -> Result<()> {
    let ndk = find_ndk()?;
    let tools = ndk.join("toolchains/llvm/prebuilt").join(host_tag());
    if !tools.is_dir() {
        bail!("NDK incomplet : {} n'existe pas", tools.display());
    }
    let shim = write_shim(&ndk)?;
    let profile = if release { "release" } else { "debug" };
    for abi in &ABIS {
        let mut command = cargo();
        command
            .env("ANDROID_NDK_HOME", &shim)
            .envs(target_env(&tools, abi, cfg!(windows)))
            .args(build_args(abi, release));
        run_step(&mut command, &format!("bibliothèque {}", abi.directory))?;
        let built = target_dir()
            .join(abi.target)
            .join(profile)
            .join("libsandfight_android.so");
        if release {
            shipped::refuse_dev_tools(&built)?;
        }
        let library = library_path(&workspace_root(), abi);
        if let Some(parent) = library.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("création de {}", parent.display()))?;
        }
        std::fs::copy(&built, &library)
            .with_context(|| format!("copie de {} vers {}", built.display(), library.display()))?;
        let bytes = std::fs::metadata(&library)?.len();
        println!("{} : {bytes} octets", library.display());
    }
    Ok(())
}

pub fn version_code(version: &str) -> Result<u32> {
    let core = version.split(['-', '+']).next().unwrap_or_default();
    let parts: Vec<Option<u32>> = core.split('.').map(|part| part.parse().ok()).collect();
    let [Some(major), Some(minor @ 0..100), Some(patch @ 0..100)] = parts.as_slice() else {
        bail!("version non prise en charge : {version}");
    };
    let code = major * 10_000 + minor * 100 + patch;
    if code == 0 {
        bail!("version non prise en charge : {version}");
    }
    Ok(code)
}

pub fn ndk_revision(properties: &str) -> Option<&str> {
    properties
        .lines()
        .filter_map(|line| line.split_once('='))
        .find(|(key, _)| key.trim() == "Pkg.Revision")
        .map(|(_, value)| value.trim())
}

pub fn gradle_args(
    release: bool,
    version: &str,
    ndk: &str,
    ndk_path: &Path,
) -> Result<Vec<String>> {
    let task = if release {
        "assembleRelease"
    } else {
        "assembleDebug"
    };
    Ok(vec![
        task.to_string(),
        format!("-PsandfightVersionName={version}"),
        format!("-PsandfightVersionCode={}", version_code(version)?),
        format!("-PsandfightNdk={ndk}"),
        format!("-PsandfightNdkPath={}", ndk_path.display()),
    ])
}

pub fn apk_path(root: &Path, release: bool) -> PathBuf {
    let profile = if release { "release" } else { "debug" };
    root.join("mobile/android/app/build/outputs/apk")
        .join(profile)
        .join(format!("app-{profile}.apk"))
}

fn gradle() -> Command {
    let default = if cfg!(windows) {
        "gradle.bat"
    } else {
        "gradle"
    };
    Command::new(std::env::var_os("GRADLE").unwrap_or_else(|| default.into()))
}

pub fn android(release: bool) -> Result<()> {
    let ndk = find_ndk()?;
    let properties = ndk.join("source.properties");
    let properties = std::fs::read_to_string(&properties)
        .with_context(|| format!("lecture de {}", properties.display()))?;
    let ndk_version = ndk_revision(&properties).context("version du NDK illisible")?;
    let args = gradle_args(release, env!("CARGO_PKG_VERSION"), ndk_version, &ndk)?;
    android_libs(release)?;
    let root = workspace_root();
    run_step(
        gradle().current_dir(root.join("mobile/android")).args(args),
        "application Android",
    )?;
    let built = apk_path(&root, release);
    let directory = target_dir().join("dist");
    std::fs::create_dir_all(&directory)
        .with_context(|| format!("création de {}", directory.display()))?;
    let package = directory.join("sandfight-android.apk");
    std::fs::copy(&built, &package)
        .with_context(|| format!("copie de {} vers {}", built.display(), package.display()))?;
    let bytes = std::fs::metadata(&package)?.len();
    println!("{} : {bytes} octets", package.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_three_architectures_are_named() {
        let names: Vec<(&str, &str, &str)> = ABIS
            .iter()
            .map(|abi| (abi.target, abi.directory, abi.clang))
            .collect();
        assert_eq!(
            names,
            [
                (
                    "aarch64-linux-android",
                    "arm64-v8a",
                    "aarch64-linux-android"
                ),
                (
                    "armv7-linux-androideabi",
                    "armeabi-v7a",
                    "armv7a-linux-androideabi"
                ),
                ("x86_64-linux-android", "x86_64", "x86_64-linux-android"),
            ]
        );
    }

    #[test]
    fn every_target_gets_its_compiler_and_sysroot() {
        let tools = PathBuf::from("/ndk/toolchains/llvm/prebuilt/linux-x86_64");
        for (windows, compiler) in [
            (false, "armv7a-linux-androideabi26-clang"),
            (true, "armv7a-linux-androideabi26-clang.cmd"),
        ] {
            let variables = target_env(&tools, &ABIS[1], windows);
            let value = |name: &str| {
                variables
                    .iter()
                    .find(|(key, _)| key == name)
                    .map(|(_, value)| value.clone())
                    .unwrap_or_else(|| panic!("{name}"))
            };
            let clang = tools.join("bin").join(compiler).display().to_string();
            assert_eq!(value("CARGO_TARGET_ARMV7_LINUX_ANDROIDEABI_LINKER"), clang);
            assert_eq!(value("CC_armv7_linux_androideabi"), clang);
            assert!(value("AR_armv7_linux_androideabi").ends_with("llvm-ar"));
            let bindgen = value("BINDGEN_EXTRA_CLANG_ARGS_armv7_linux_androideabi");
            let sysroot = format!("--sysroot={}", tools.join("sysroot").display());
            assert!(bindgen.contains(&sysroot), "{bindgen}");
            assert!(bindgen.contains("--target=armv7a-linux-androideabi26"));
        }
    }

    #[test]
    fn the_ndk_toolchain_gets_a_numbered_platform() {
        assert_eq!(
            toolchain_shim(Path::new("/sdk/ndk/29")),
            "set(ANDROID_PLATFORM android-26)\nset(CMAKE_SYSTEM_VERSION 26)\ninclude(\"/sdk/ndk/29/build/cmake/android.toolchain.cmake\")\n"
        );
    }

    #[test]
    fn the_newest_ndk_of_the_sdk_is_chosen() {
        assert_eq!(
            newest_version(["9.0.1", "29.0.14206865", "28.2.1", "notes"]),
            Some("29.0.14206865")
        );
        assert_eq!(newest_version(["notes"]), None);
    }

    #[test]
    fn libraries_land_in_the_android_project() {
        assert_eq!(
            library_path(Path::new("/repo"), &ABIS[0]),
            Path::new("/repo/mobile/android/app/src/main/jniLibs/arm64-v8a/libsandfight.so")
        );
        assert_eq!(
            build_args(&ABIS[2], true),
            [
                "build",
                "-p",
                "sf-mobile",
                "--lib",
                "--target",
                "x86_64-linux-android",
                "--release"
            ]
        );
    }

    #[test]
    fn the_version_code_follows_the_version() {
        assert_eq!(version_code("0.1.0").unwrap(), 100);
        assert_eq!(version_code("1.2.3").unwrap(), 10203);
        assert_eq!(version_code("12.34.56").unwrap(), 123_456);
        assert_eq!(version_code("2.0.1-rc.1").unwrap(), 20001);
    }

    #[test]
    fn a_version_that_cannot_be_ordered_is_refused() {
        for version in ["", "1.2", "1.2.3.4", "1.100.0", "1.0.100", "a.b.c", "0.0.0"] {
            assert!(version_code(version).is_err(), "{version}");
        }
    }

    #[test]
    fn gradle_gets_the_version_and_the_ndk() {
        assert_eq!(
            gradle_args(true, "1.2.3", "29.0.1", Path::new("/ndk")).unwrap(),
            [
                "assembleRelease",
                "-PsandfightVersionName=1.2.3",
                "-PsandfightVersionCode=10203",
                "-PsandfightNdk=29.0.1",
                "-PsandfightNdkPath=/ndk",
            ]
        );
        assert_eq!(
            gradle_args(false, "1.2.3", "29.0.1", Path::new("/ndk")).unwrap()[0],
            "assembleDebug"
        );
    }

    #[test]
    fn the_ndk_revision_comes_from_its_properties() {
        assert_eq!(
            ndk_revision("Pkg.Desc = Android NDK\nPkg.Revision = 29.0.14206865\n"),
            Some("29.0.14206865")
        );
        assert_eq!(ndk_revision("Pkg.Desc = Android NDK\n"), None);
    }

    #[test]
    fn the_package_is_read_where_gradle_writes_it() {
        assert_eq!(
            apk_path(Path::new("/repo"), true),
            Path::new("/repo/mobile/android/app/build/outputs/apk/release/app-release.apk")
        );
        assert_eq!(
            apk_path(Path::new("/repo"), false),
            Path::new("/repo/mobile/android/app/build/outputs/apk/debug/app-debug.apk")
        );
    }
}
