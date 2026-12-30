#!/bin/sh
# Installs the disk image on a Mac and starts the app against the simulator, to see that it opens
# and finds the synth. For the build machine: it replaces /Applications/P12 Studio.app and the
# app's settings.
#   packaging/macos/try.sh <disk image> <source folder> <folder for the log and screenshot>
set -e
dmg=$1 src=$2 out=$3
mkdir -p "$out"

(cd "$src" && cargo build --locked --release -p p12-sim -p p12-cli)
"$src/target/release/p12-sim" --verbose > "$out/sim.log" 2>&1 &
sim=$!
trap 'kill $sim 2>/dev/null || true' EXIT
sleep 3
"$src/target/release/p12" --port simulator identify

volume=$(mktemp -d)
hdiutil attach -quiet -nobrowse -mountpoint "$volume" "$dmg"
rm -rf "/Applications/P12 Studio.app"
cp -R "$volume/P12 Studio.app" /Applications/
hdiutil detach -quiet "$volume"
codesign --verify --strict "/Applications/P12 Studio.app"
lipo -archs "/Applications/P12 Studio.app/Contents/MacOS/p12-studio"

# The disclaimer counts as accepted, so that the screenshot shows the app itself.
settings="$HOME/Library/Application Support/app.p12librarian"
mkdir -p "$settings"
echo '{"disclaimer_accepted": 4}' > "$settings/settings.json"

before=$(wc -l < "$out/sim.log")
open -n "/Applications/P12 Studio.app"
sleep 30
screencapture -x "$out/screen.png" || echo "No screenshot."
pgrep -x p12-studio || { echo "The app is not running."; exit 1; }
pkill -x p12-studio
tail -n +"$((before + 1))" "$out/sim.log" > "$out/app.log"
cat "$out/app.log"
[ -s "$out/app.log" ] || { echo "The app sent the simulator nothing."; exit 1; }
echo "The app started and talked to the simulator."
