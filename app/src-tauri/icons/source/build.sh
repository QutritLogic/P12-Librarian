#!/usr/bin/env bash
# Rebuilds the app icons in app/src-tauri/icons/ from icon.svg (48 px and up) and
# icon-16.svg, icon-24.svg and icon-32.svg (drawn on the pixel grid so they stay sharp).
# Needs inkscape or rsvg-convert (librsvg), ImageMagick (convert) and the app's npm dependencies.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
icons=$(dirname "$here")
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

if command -v inkscape >/dev/null; then
  render() { inkscape "$here/$1" -w "$2" -h "$2" -o "$3" 2>/dev/null; }
else
  render() { rsvg-convert -w "$2" -h "$2" "$here/$1" -o "$3"; }
fi

render icon.svg 1024 "$tmp/icon-1024.png"
(cd "$icons/../.." && npx tauri icon "$tmp/icon-1024.png" -o "$tmp/out" >/dev/null 2>&1)
for f in 64x64.png 128x128.png 128x128@2x.png icon.png icon.icns; do
  cp "$tmp/out/$f" "$icons/$f"
done

for s in 16 24 32; do render "icon-$s.svg" "$s" "$tmp/$s.png"; done
for s in 48 64 256; do render icon.svg "$s" "$tmp/$s.png"; done
cp "$tmp/32.png" "$icons/32x32.png"
convert "$tmp"/{16,24,32,48,64,256}.png "$icons/icon.ico"
