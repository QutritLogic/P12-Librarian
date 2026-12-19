#!/bin/sh
# Builds the .deb (Debian, Ubuntu, Linux Mint) of the app drawn with egui (crates/p12-gui,
# installed as p12-librarian) and the p12 command-line tool. Needs cargo, dpkg-deb, strip and
# objdump (build-essential).
#
# The binaries need the glibc of the system they're built on, or newer, so build on the oldest
# system the package should install on (Linux Mint 22 / Ubuntu 24.04 for the releases).
#   packaging/deb/build.sh    ->  target/deb/p12-librarian_<version>_amd64.deb
set -e
cd "$(dirname "$0")/../.."
repo=$(pwd)

version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)
out=target/deb
root=$out/root
rm -rf "$root"

# Panic messages hold source paths; keep the build machine's (and its user's name) out. A target
# directory of its own, so these flags don't make the usual builds start over.
cargo_home=${CARGO_HOME:-$HOME/.cargo}
RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$cargo_home=/cargo --remap-path-prefix=$repo=/p12-librarian" \
  cargo build --locked --release -p p12-gui -p p12-cli --target-dir "$out/build"

install -Dm755 "$out/build/release/p12-librarian-egui" "$root/usr/bin/p12-librarian"
install -Dm755 "$out/build/release/p12" "$root/usr/bin/p12"
strip --strip-unneeded "$root/usr/bin/p12-librarian" "$root/usr/bin/p12"
install -Dm644 packaging/linux/p12-librarian.desktop "$root/usr/share/applications/P12 Librarian.desktop"

icons=app/src-tauri/icons
for size in 32 64 128; do
  install -Dm644 "$icons/${size}x${size}.png" "$root/usr/share/icons/hicolor/${size}x${size}/apps/p12-librarian.png"
done
install -Dm644 "$icons/128x128@2x.png" "$root/usr/share/icons/hicolor/256x256/apps/p12-librarian.png"
install -Dm644 "$icons/icon.png" "$root/usr/share/icons/hicolor/512x512/apps/p12-librarian.png"

doc=$root/usr/share/doc/p12-librarian
install -Dm644 -t "$doc" LICENSE DISCLAIMER.md THIRD-PARTY-NOTICES.md
install -Dm644 licenses/rust.md "$doc/licenses/rust.md"
install -Dm644 crates/p12-gui/assets/fonts/fira-code/OFL.txt "$doc/fonts/FiraCode-OFL.txt"
install -Dm644 app/src/assets/fonts/jetbrains-mono/OFL.txt "$doc/fonts/JetBrainsMono-OFL.txt"
install -Dm644 app/src/assets/fonts/hack/LICENSE.md "$doc/fonts/Hack-LICENSE.md"

# The newest glibc symbol version the binaries use.
glibc=$(objdump -T "$root/usr/bin/p12-librarian" "$root/usr/bin/p12" |
  grep -o 'GLIBC_[0-9][0-9.]*' | sed 's/GLIBC_//' | sort -V | tail -n 1)

# The app links only to ALSA, glibc and libgcc. winit and glow load the rest when it starts:
# OpenGL (GLX on X11, EGL on Wayland), the X11 and xcb libraries, Wayland's, and xkbcommon.
# File dialogs go through the desktop portal, or zenity without one.
mkdir -p "$root/DEBIAN"
cat > "$root/DEBIAN/control" <<CONTROL
Package: p12-librarian
Version: $version
Architecture: amd64
Installed-Size: $(du -sk "$root/usr" | cut -f1)
Maintainer: Qutrit <qutritlogic@proton.me>
Section: sound
Priority: optional
Homepage: https://qutrit.se/p12-librarian/
Depends: libc6 (>= $glibc), libgcc-s1, libasound2t64 | libasound2, libgl1, libegl1, libx11-6, libx11-xcb1, libxcb1, libxcursor1, libxi6, libxrandr2, libxkbcommon0, libxkbcommon-x11-0, libwayland-client0, libwayland-cursor0, libwayland-egl1
Recommends: xdg-desktop-portal-gtk | xdg-desktop-portal-backend | zenity, xdg-utils
Conflicts: dsi-prophet-12-librarian, dsi-prophet-12-patch-librarian
Replaces: dsi-prophet-12-librarian, dsi-prophet-12-patch-librarian
Description: Patch librarian for the Sequential Prophet 12
 Back up, browse, search, rename and restore the programs of a Dave Smith Instruments
 Prophet 12 over MIDI SysEx, with automatic backups and verification of every write.
 Includes the p12 command-line tool.
CONTROL
(cd "$root" && find usr -type f -exec md5sum {} + | sort -k 2) > "$root/DEBIAN/md5sums"

deb=$out/p12-librarian_${version}_amd64.deb
dpkg-deb --root-owner-group -Zxz --build "$root" "$deb"
echo "Wrote $deb"
