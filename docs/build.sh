#!/bin/sh
# Builds the user guide PDF that the app opens on F1. Needs the typst CLI
# (cargo install --locked typst-cli) and fontconfig's fc-match.
#
# typst sees only the fonts below, so the PDF comes out the same on every system:
# the Ubuntu font in docs/fonts/ (the variable font that Linux Mint has; Arch's
# static Ubuntu files have different metrics and a Condensed face that typst takes
# for the regular one), and Ubuntu Italic, DejaVu Sans, DejaVu Sans Mono and
# FiraCode Nerd Font Mono from the system.
set -e
cd "$(dirname "$0")"

fonts=$(mktemp -d)
trap 'rm -rf "$fonts"' EXIT
cp fonts/*.ttf "$fonts/"
for pattern in "Ubuntu:italic" \
  "DejaVu Sans" "DejaVu Sans:bold" "DejaVu Sans:oblique" "DejaVu Sans:bold:oblique" \
  "DejaVu Sans Mono" "DejaVu Sans Mono:bold" "DejaVu Sans Mono:oblique" \
  "FiraCode Nerd Font Mono"; do
  family=${pattern%%:*}
  case ",$(fc-match -f '%{family}' "$pattern")," in
    *",$family,"*) cp "$(fc-match -f '%{file}' "$pattern")" "$fonts/" ;;
    *) echo "Font $pattern isn't installed (Mint: fonts-ubuntu, fonts-dejavu; Arch: ttf-ubuntu-font-family, ttf-dejavu; FiraCode from nerdfonts.com)" >&2; exit 1 ;;
  esac
done

typst compile --ignore-system-fonts --font-path "$fonts" --root .. user-guide.typ ../app/src-tauri/resources/user-guide.pdf
echo "Wrote app/src-tauri/resources/user-guide.pdf"
