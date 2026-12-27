# Linux GTK frontend

The GTK frontend is an opt-in Linux application. Install GTK 4 development files and `pkg-config`, then run:

```sh
cargo run -p droiddiag-gui --features gtk --bin droiddiag-gui-gtk
cargo run -p droiddiag-gui --features gtk --bin droiddiag-gui-gtk -- --lang en --adb /path/to/adb
```

It uses the shared controller and accepts the same `--dir`, `--install`, `--lang`, `--adb`, and saved-report path arguments as the existing GUI. The existing `droiddiag-gui` binary remains the default `egui` frontend.

# macOS AppKit frontend

The AppKit frontend is an opt-in macOS app bundle. It uses native AppKit controls and the same shared controller as the existing `egui` frontend.

```sh
sh droiddiag-gui/scripts/run-appkit-macos.sh
```

The script builds the AppKit binary, packages it as `target/DroidDiag.app`, and opens it through LaunchServices. The existing `droiddiag-gui` binary remains the default frontend. The AppKit app accepts the same `--dir`, `--install`, `--lang`, `--adb`, and saved-report path arguments.