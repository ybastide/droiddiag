#[cfg(target_os = "linux")]
fn main() {
    droiddiag_gui::gtk::run();
}

#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("The GTK frontend is available only on Linux.");
}
