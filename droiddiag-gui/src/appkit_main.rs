#[cfg(target_os = "macos")]
fn main() {
    droiddiag_gui::appkit::run();
}

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("The AppKit frontend is available only on macOS.");
}
