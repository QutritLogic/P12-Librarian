#!/bin/sh
# Builds the egui app and the p12 tool for the Linux packages (packaging/deb, packaging/appimage)
# into target/linux/release/: p12-librarian-egui and p12.
#
# Panic messages hold source paths; --remap-path-prefix keeps the build machine's (and its user's
# name) out. A target directory of its own, so these flags don't make the usual builds start over.
set -e
cd "$(dirname "$0")/../.."
cargo_home=${CARGO_HOME:-$HOME/.cargo}
RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$cargo_home=/cargo --remap-path-prefix=$(pwd)=/p12-librarian" \
  cargo build --locked --release -p p12-gui -p p12-cli --target-dir target/linux
