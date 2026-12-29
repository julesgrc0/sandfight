use std::env;
use std::fs;
use std::path::PathBuf;

const EMPTY_ARCHIVE: &[u8] = b"!<arch>\n";
const EXPORTS: &str = "{ global: ANativeActivity_onCreate; };\n";

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("android") {
        return;
    }
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    for library in ["libGLdispatch.a", "libX11.a"] {
        fs::write(out_dir.join(library), EMPTY_ARCHIVE).unwrap();
    }
    let exports = out_dir.join("exports.map");
    fs::write(&exports, EXPORTS).unwrap();
    println!("cargo:rustc-link-search=native={}", out_dir.display());
    println!(
        "cargo:rustc-link-arg=-Wl,--version-script={}",
        exports.display()
    );
    for argument in [
        "-Wl,-u,ANativeActivity_onCreate",
        "-Wl,--wrap=fopen",
        "-Wl,--wrap=eglCreateContext",
        "-Wl,-z,max-page-size=16384",
        "-Wl,-soname,libsandfight.so",
        "-lGLESv3",
    ] {
        println!("cargo:rustc-link-arg={argument}");
    }
}
