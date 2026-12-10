fn main() {
    println!("cargo:rustc-link-lib=dylib=ucrt");
    tauri_build::build();
}
