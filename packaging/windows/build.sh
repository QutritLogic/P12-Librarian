#!/bin/sh
# Builds the Windows installer of the app drawn with egui (crates/p12-gui), on Linux. Needs
# cargo-xwin, the x86_64-pc-windows-msvc Rust target, clang, lld, llvm (for llvm-rc) and NSIS
# (makensis); see README.md, "Windows installer, built on Linux". XWIN_ACCEPT_LICENSE=1 accepts
# the licence of the Microsoft libraries that cargo-xwin downloads.
#   XWIN_ACCEPT_LICENSE=1 packaging/windows/build.sh
#     ->  target/windows/P12-Librarian_<version>_x64-setup.exe
set -e
cd "$(dirname "$0")/../.."

version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)
target=x86_64-pc-windows-msvc
out=target/windows
stage=$out/stage
rm -rf "$stage"

# crt-static links the C runtime into the .exe, so it doesn't need the Visual C++
# Redistributable (VCRUNTIME140.dll), which a fresh Windows may not have.
cargo_home=${CARGO_HOME:-$HOME/.cargo}
RUSTFLAGS="${RUSTFLAGS:-} -C target-feature=+crt-static --remap-path-prefix=$cargo_home=/cargo --remap-path-prefix=$(pwd)=/p12-librarian" \
  cargo xwin build --locked --release -p p12-gui --target "$target" --target-dir "$out"

install -Dm644 "$out/$target/release/p12-librarian-egui.exe" "$stage/p12-librarian.exe"
install -Dm644 -t "$stage" LICENSE DISCLAIMER.md THIRD-PARTY-NOTICES.md
install -Dm644 licenses/rust.md "$stage/licenses/rust.md"
install -Dm644 crates/p12-gui/assets/fonts/fira-code/OFL.txt "$stage/fonts/FiraCode-OFL.txt"
install -Dm644 app/src/assets/fonts/jetbrains-mono/OFL.txt "$stage/fonts/JetBrainsMono-OFL.txt"
install -Dm644 app/src/assets/fonts/hack/LICENSE.md "$stage/fonts/Hack-LICENSE.md"

makensis -V2 -INPUTCHARSET UTF8 \
  "-DVERSION=$version" \
  "-DSTAGE=$(pwd)/$stage" \
  "-DICON=$(pwd)/crates/p12-gui/assets/windows/p12-librarian.ico" \
  "-DOUTFILE=$(pwd)/$out/P12-Librarian_${version}_x64-setup.exe" \
  packaging/windows/installer.nsi
echo "Wrote $out/P12-Librarian_${version}_x64-setup.exe"
