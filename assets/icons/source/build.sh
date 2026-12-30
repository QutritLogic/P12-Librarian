#!/usr/bin/env bash
# Rebuilds the app icons in assets/icons/ from icon.svg (48 px and up) and icon-32.svg
# (drawn on the pixel grid so it stays sharp), and the Windows icon, which also takes
# icon-16.svg and icon-24.svg.
# Needs inkscape or rsvg-convert (librsvg); the Windows icon needs ImageMagick.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
icons=$(dirname "$here")

if command -v inkscape >/dev/null; then
  render() { inkscape "$here/$1" -w "$2" -h "$2" -o "$3" 2>/dev/null; }
else
  render() { rsvg-convert -w "$2" -h "$2" "$here/$1" -o "$3"; }
fi

render icon-32.svg 32 "$icons/32x32.png"
render icon.svg 64 "$icons/64x64.png"
render icon.svg 128 "$icons/128x128.png"
render icon.svg 256 "$icons/128x128@2x.png"
render icon.svg 512 "$icons/icon.png"

tmp=$(mktemp -d)
trap 'rm -r "$tmp"' EXIT
for size in 16 24 32; do render "icon-$size.svg" "$size" "$tmp/$size.png"; done
for size in 48 64 256; do render icon.svg "$size" "$tmp/$size.png"; done
magick "$tmp"/{16,24,32,48,64,256}.png "$icons/../../crates/p12-gui/assets/windows/p12-studio.ico"
