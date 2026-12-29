#!/usr/bin/env bash
# Build the files for a release: the AppImage, the .deb and their checksums.
#   scripts/package.sh        results go to target/release/bundle/release/
# Run it on Ubuntu or Debian: the AppImage takes its libraries from this system,
# so it needs a system at least as new wherever it runs. Besides what "Build it"
# in the README lists, this needs patchelf and the GStreamer base and good plugins.
set -euo pipefail
cd "$(dirname "$0")/.."

out="${CARGO_TARGET_DIR:-target}/release/bundle"
plugins="/usr/lib/$(uname -m)-linux-gnu/gstreamer-1.0"

# Tauri packs every GStreamer plugin it finds. The app only plays Ogg/Opus, so
# give it just what that takes (all LGPL).
picked=$(mktemp -d)
trap 'rm -rf "$picked"' EXIT
for name in app audioconvert audiofx audiomixer audioparsers audiorate audioresample \
  audiotestsrc autodetect coreelements coretracers gio interleave ogg opus playback \
  pulseaudio rawparse typefindfunctions volume; do
  cp -L "$plugins/libgst$name.so" "$picked/"
done

[ -d node_modules ] || npm ci
rm -rf "$out/release" "$out/deb" "$out/appimage"
GSTREAMER_PLUGINS_DIR="$picked" APPIMAGE_EXTRACT_AND_RUN=1 \
  npm run tauri build -- --bundles deb,appimage

mkdir -p "$out/release"
mv "$out"/deb/*.deb "$out"/appimage/*.AppImage "$out/release/"
cd "$out/release"
sha256sum -- *.deb *.AppImage > SHA256SUMS
ls -l
