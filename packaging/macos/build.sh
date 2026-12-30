#!/bin/sh
# Builds P12 Studio.app for Intel and Apple chips in one, and a disk image of it. Runs on macOS
# with both Rust targets (rustup target add x86_64-apple-darwin aarch64-apple-darwin).
#   packaging/macos/build.sh [source folder]  ->  <source>/target/macos/P12-Studio_<version>_universal.dmg
#
# The app is signed ad hoc, not with an Apple Developer ID, so it isn't notarized and macOS
# asks the user to allow it the first time (see docs/macos.md).
set -e
cd "${1:-$(dirname "$0")/../..}"

version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)
out=target/macos
app="$out/dmg/P12 Studio.app"
rm -rf "$out/dmg" "$out/icon.iconset"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources/fonts" "$app/Contents/Resources/licenses" "$out/icon.iconset"

export MACOSX_DEPLOYMENT_TARGET=11.0
cargo_home=${CARGO_HOME:-$HOME/.cargo}
# Panic messages hold source paths; keep the build machine's out.
export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$cargo_home=/cargo --remap-path-prefix=$(pwd)=/p12-studio"
for target in aarch64-apple-darwin x86_64-apple-darwin; do
  cargo build --locked --release -p p12-gui --target "$target"
done
lipo -create -output "$app/Contents/MacOS/p12-studio" \
  target/aarch64-apple-darwin/release/p12-studio target/x86_64-apple-darwin/release/p12-studio
strip -x "$app/Contents/MacOS/p12-studio"

for size in 16 32 128 256 512; do
  sips -z $size $size assets/icons/icon.png --out "$out/icon.iconset/icon_${size}x${size}.png" >/dev/null
  double=$((size * 2))
  if [ $double -le 512 ]; then
    sips -z $double $double assets/icons/icon.png --out "$out/icon.iconset/icon_${size}x${size}@2x.png" >/dev/null
  fi
done
iconutil -c icns -o "$app/Contents/Resources/p12-studio.icns" "$out/icon.iconset"

resources="$app/Contents/Resources"
cp LICENSE DISCLAIMER.md THIRD-PARTY-NOTICES.md "$resources/"
cp licenses/rust.md "$resources/licenses/"
cp crates/p12-gui/assets/fonts/fira-code/OFL.txt "$resources/fonts/FiraCode-OFL.txt"
cp assets/fonts/jetbrains-mono/OFL.txt "$resources/fonts/JetBrainsMono-OFL.txt"
cp assets/fonts/hack/LICENSE.md "$resources/fonts/Hack-LICENSE.md"

cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>P12 Studio</string>
  <key>CFBundleDisplayName</key><string>P12 Studio</string>
  <key>CFBundleIdentifier</key><string>se.qutrit.p12studio</string>
  <key>CFBundleExecutable</key><string>p12-studio</string>
  <key>CFBundleIconFile</key><string>p12-studio</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.music</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSHumanReadableCopyright</key><string>Copyright © Daniel Sandberg. MIT License.</string>
  <key>NSDocumentsFolderUsageDescription</key><string>P12 Studio keeps its backups of the synth's programs in Documents.</string>
</dict>
</plist>
PLIST

codesign --force --sign - "$app"
codesign --verify --strict "$app"
ln -s /Applications "$out/dmg/Applications"
dmg="$out/P12-Studio_${version}_universal.dmg"
rm -f "$dmg"
hdiutil create -quiet -volname "P12 Studio" -srcfolder "$out/dmg" -format UDZO "$dmg"
echo "Wrote $dmg"
