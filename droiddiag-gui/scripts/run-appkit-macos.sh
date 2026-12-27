#!/bin/sh
set -eu

script_dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
repo_root=$(CDPATH= cd -- "$script_dir/../.." && pwd)
cd "$repo_root"

cargo build -p droiddiag-gui --features appkit --bin droiddiag-gui-appkit

bundle="$repo_root/target/DroidDiag.app"
mkdir -p "$bundle/Contents/MacOS"
cp "$repo_root/target/debug/droiddiag-gui-appkit" "$bundle/Contents/MacOS/droiddiag-gui-appkit"
cp "$script_dir/../appkit/Info.plist" "$bundle/Contents/Info.plist"
open -n "$bundle" --args "$@"