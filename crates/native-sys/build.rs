use std::path::PathBuf;

fn main() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root");
    let native = root.join("crates/native-sys/native");

    let dst = cmake::Config::new(&native)
        .define("CMAKE_C_COMPILER", "clang")
        .define("CMAKE_CXX_COMPILER", "clang++")
        .define("CMAKE_BUILD_TYPE", "Release")
        .build();

    println!("cargo:root={}", dst.display());
    println!("cargo:rerun-if-changed={}", native.display());
}
