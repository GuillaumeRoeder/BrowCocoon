fn main() {
    println!("cargo:rustc-link-lib=hunspell");
    tauri_build::build()
}
