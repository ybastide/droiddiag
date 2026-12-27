#[cfg(target_os = "macos")]
fn main() {
    println!("cargo:rerun-if-changed=src/appkit.m");
    if std::env::var_os("CARGO_FEATURE_APPKIT").is_none() {
        return;
    }
    cc::Build::new()
        .file("src/appkit.m")
        .flag("-fobjc-arc")
        .flag("-fblocks")
        .compile("droiddiag_appkit");
    println!("cargo:rustc-link-lib=framework=AppKit");
    println!("cargo:rustc-link-lib=framework=Foundation");
}

#[cfg(not(target_os = "macos"))]
fn main() {}
