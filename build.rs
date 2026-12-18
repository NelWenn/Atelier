//! Links the app icon (assets/icons/atelier.res, made by make.py) and its manifest (Windows 10+, never elevated, current controls) into the exe.

fn main() {
    println!("cargo:rerun-if-changed=assets/icons/atelier.res");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
        println!("cargo:rustc-link-arg-bins={}", std::path::Path::new(&dir).join("assets/icons/atelier.res").display());
    }
}
