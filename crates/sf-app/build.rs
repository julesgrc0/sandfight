use std::env;
use std::fs;
use std::path::PathBuf;

const EMPTY_ARCHIVE: &[u8] = b"!<arch>\n";

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let target = env::var("CARGO_CFG_TARGET_OS");
    if target.as_deref() == Ok("macos") {
        let plist = manifest_dir.join("macos").join("Info.plist");
        println!(
            "cargo:rustc-link-arg-bins=-Wl,-sectcreate,__TEXT,__info_plist,{}",
            plist.display()
        );
        println!("cargo:rerun-if-changed={}", plist.display());
    }
    if target.as_deref() != Ok("emscripten") {
        return;
    }
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let library = manifest_dir.join("js").join("sf_net.js");
    println!(
        "cargo:rustc-link-arg-bins=--js-library={}",
        library.display()
    );
    println!("cargo:rerun-if-changed={}", library.display());
    fs::write(out_dir.join("libGLdispatch.a"), EMPTY_ARCHIVE).unwrap();
    println!("cargo:rustc-link-search=native={}", out_dir.display());
    println!("cargo:rustc-link-arg-bins=-sMIN_WEBGL_VERSION=2");
    println!("cargo:rustc-link-arg-bins=-sMAX_WEBGL_VERSION=2");
    let unoptimized = matches!(env::var("OPT_LEVEL").as_deref(), Ok("0" | "1"));
    if !unoptimized {
        let externs = manifest_dir.join("js").join("externs.js");
        println!("cargo:rustc-link-arg-bins=-Oz");
        println!("cargo:rustc-link-arg-bins=-sBINARYEN_EXTRA_PASSES=--flatten,--rereloop,-Oz,-Oz");
        println!("cargo:rustc-link-arg-bins=-sFILESYSTEM=0");
        println!("cargo:rustc-link-arg-bins=--closure=1");
        println!(
            "cargo:rustc-link-arg-bins=--closure-args=--externs={}",
            externs.display()
        );
        println!("cargo:rustc-link-arg-bins=-sENVIRONMENT=web");
        println!("cargo:rerun-if-changed={}", externs.display());
    }
}
