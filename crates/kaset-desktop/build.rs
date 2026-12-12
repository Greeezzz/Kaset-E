fn main() {
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os == "windows" {
        let target_env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
        if target_env == "gnu" {
            println!("cargo:rustc-link-arg=-Wl,--stack,8388608");
        } else {
            println!("cargo:rustc-link-arg=/STACK:8388608");
        }
        println!("cargo:rerun-if-changed=app.rc");
        println!("cargo:rerun-if-changed=../../src-tauri/icons/icon.ico");
        let _ = embed_resource::compile("app.rc", embed_resource::NONE);
    }
}
