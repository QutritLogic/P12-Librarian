#!/bin/sh
# Builds the AppImage of the app drawn with egui (crates/p12-gui). Needs cargo, curl, strip and
# sha256sum. The first run downloads appimagetool 1.9.1 and the AppImage type2 runtime from
# GitHub into target/appimage/tools/ and checks them against the checksums below.
#
# The app needs the glibc of the system it's built on, or newer, so build on the oldest system it
# should run on (Linux Mint 22 / Ubuntu 24.04 for the releases). No libraries are bundled: the
# app links only to glibc, libgcc and ALSA, and loads OpenGL, X11 or Wayland and xkbcommon from
# the system when it starts, as it must for the graphics driver.
#   packaging/appimage/build.sh    ->  target/appimage/P12-Librarian_<version>_x86_64.AppImage
set -e
cd "$(dirname "$0")/../.."

version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)
out=target/appimage
tools=$out/tools
appdir=$out/AppDir

# fetch FILE URL SHA256: download FILE once, and check it every time.
fetch() {
  if [ ! -f "$tools/$1" ]; then
    mkdir -p "$tools"
    curl -fL --proto '=https' -o "$tools/$1.part" "$2"
    mv "$tools/$1.part" "$tools/$1"
  fi
  echo "$3  $tools/$1" | sha256sum -c --quiet -
}
fetch appimagetool-x86_64.AppImage \
  https://github.com/AppImage/appimagetool/releases/download/1.9.1/appimagetool-x86_64.AppImage \
  ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0
fetch runtime-x86_64 \
  https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64 \
  2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d
chmod +x "$tools/appimagetool-x86_64.AppImage"

sh packaging/linux/build-binaries.sh

rm -rf "$appdir"
install -Dm755 target/linux/release/p12-librarian-egui "$appdir/usr/bin/p12-librarian"
strip --strip-unneeded "$appdir/usr/bin/p12-librarian"
ln -s usr/bin/p12-librarian "$appdir/AppRun"
install -Dm644 packaging/linux/p12-librarian.desktop "$appdir/p12-librarian.desktop"
install -Dm644 app/src-tauri/icons/128x128@2x.png "$appdir/p12-librarian.png"
ln -s p12-librarian.png "$appdir/.DirIcon"

doc=$appdir/usr/share/doc/p12-librarian
install -Dm644 -t "$doc" LICENSE DISCLAIMER.md THIRD-PARTY-NOTICES.md
install -Dm644 licenses/rust.md "$doc/licenses/rust.md"
install -Dm644 crates/p12-gui/assets/fonts/fira-code/OFL.txt "$doc/fonts/FiraCode-OFL.txt"
install -Dm644 app/src/assets/fonts/jetbrains-mono/OFL.txt "$doc/fonts/JetBrainsMono-OFL.txt"
install -Dm644 app/src/assets/fonts/hack/LICENSE.md "$doc/fonts/Hack-LICENSE.md"

# Extract-and-run, so appimagetool works without FUSE.
appimage=$out/P12-Librarian_${version}_x86_64.AppImage
ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 "$tools/appimagetool-x86_64.AppImage" --no-appstream \
  --runtime-file "$tools/runtime-x86_64" "$appdir" "$appimage"
echo "Wrote $appimage"
