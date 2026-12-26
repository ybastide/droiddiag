#!/usr/bin/env bash
# Construit les deux paquets .deb à partir des programmes déjà compilés
# (cargo build --release). Sortie : dossier donné, sinon target/deb.
# Nécessite dpkg-dev. Les paquets valent pour la glibc de la machine qui construit, et plus récente.
set -euo pipefail
cd "$(dirname "$0")/.."
sortie="${1:-target/deb}"
version="$(grep -m1 '^version' droiddiag/Cargo.toml | cut -d'"' -f2)"
arch="$(dpkg --print-architecture)"
mkdir -p "$sortie"

# faire <nom> <dépendances en plus> <recommandés> <description> ; $d contient déjà les fichiers en plus
faire() {
  local nom="$1" deps="$2" recos="$3" texte="$4" libs
  mkdir -p "$d/DEBIAN" "$d/usr/share/doc/$nom"
  install -Dm755 "target/release/$nom" "$d/usr/bin/$nom"
  cp README.md README.fr.md LICENCES-TIERCES.txt "$d/usr/share/doc/$nom/"
  printf 'https://github.com/pgrescueecosys/droiddiag\nCopyright (C) 2026 Steph\nGPL-3.0-or-later, see /usr/share/common-licenses/GPL-3\n' > "$d/usr/share/doc/$nom/copyright"
  # dpkg-shlibdeps veut un debian/control
  mkdir "$d/debian"
  printf 'Source: %s\n' "$nom" > "$d/debian/control"
  libs="$(cd "$d" && dpkg-shlibdeps -O "usr/bin/$nom" | sed -n 's/^shlibs:Depends=//p')"
  rm -r "$d/debian"
  {
    printf 'Package: %s\nVersion: %s\nArchitecture: %s\n' "$nom" "$version" "$arch"
    printf 'Maintainer: pgrescueecosys <pgrescueecosys@users.noreply.github.com>\n'
    printf 'Section: admin\nPriority: optional\nInstalled-Size: %s\n' "$(du -sk "$d" | cut -f1)"
    printf 'Depends: %s, %s\n' "$libs" "$deps"
    [ -z "$recos" ] || printf 'Recommends: %s\n' "$recos"
    printf 'Homepage: https://github.com/pgrescueecosys/droiddiag\nDescription: %s\n' "$texte"
  } > "$d/DEBIAN/control"
  chmod -R u=rwX,go=rX "$d"
  dpkg-deb --root-owner-group --build "$d" "$sortie/${nom}_${version}_${arch}.deb"
}

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
communs="adb, android-sdk-platform-tools-common, ca-certificates"

d="$tmp/cli"
faire droiddiag "$communs" "" "check and reversibly debloat an Android phone over adb
 Lists the apps of a phone plugged in over USB, with advice and a reason, then
 disables or removes the ones you choose, without root. Preview, journal, undo."

d="$tmp/gui"
mkdir -p "$d/usr/share/applications"
cat > "$d/usr/share/applications/droiddiag-gui.desktop" <<'DESK'
[Desktop Entry]
Type=Application
Name=droiddiag
GenericName=Android phone debloater
GenericName[fr]=Débloat de téléphone Android
Comment=See and take out the unwanted apps of an Android phone
Comment[fr]=Voir et retirer les applis inutiles d'un téléphone Android
Exec=droiddiag-gui
Terminal=false
Categories=System;
DESK
# ouvertes à l'exécution : dpkg-shlibdeps ne les voit pas
faire droiddiag-gui "$communs, libxkbcommon0, libxkbcommon-x11-0, libx11-6, libxcursor1, libxrandr2, libxi6, libwayland-client0, libegl1, libgl1" \
  "xdg-desktop-portal, xdg-desktop-portal-gtk | xdg-desktop-portal-lxqt, libvulkan1, droiddiag" \
  "check and reversibly debloat an Android phone (window)
 Apps of the phone by group, with the reason; tick boxes, preview, progress and
 undo. Nothing is ticked in advance."
