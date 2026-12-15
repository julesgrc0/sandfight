use std::env;
use std::path::PathBuf;

fn main() {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("emscripten") {
        return;
    }
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let library = manifest_dir
        .join("..")
        .join("..")
        .join("web")
        .join("sf_net.js");
    println!(
        "cargo:rustc-link-arg-bins=--js-library={}",
        library.display()
    );
    println!("cargo:rerun-if-changed={}", library.display());
}
