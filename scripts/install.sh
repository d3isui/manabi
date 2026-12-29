#!/usr/bin/env bash
# Build Manabi and install it for the current user (no root needed):
#   binary   ~/.local/bin/manabi
#   launcher ~/.local/share/applications/manabi.desktop
#   icon     ~/.local/share/icons/hicolor/256x256/apps/manabi.png
set -euo pipefail
cd "$(dirname "$0")/.."

[ -d node_modules ] || npm install
npm run tauri build -- --no-bundle

bin="$HOME/.local/bin"
apps="$HOME/.local/share/applications"
icons="$HOME/.local/share/icons/hicolor/256x256/apps"
mkdir -p "$bin" "$apps" "$icons"

install -m 755 target/release/manabi "$bin/manabi"
install -m 644 "src-tauri/icons/128x128@2x.png" "$icons/manabi.png"
cat > "$apps/manabi.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=Manabi
Comment=Language study with spaced repetition
Exec=$bin/manabi
Icon=manabi
Categories=Education;Languages;
Terminal=false
DESKTOP

command -v update-desktop-database >/dev/null && update-desktop-database "$apps" || true
echo "Installed. Start Manabi from your app launcher or run: $bin/manabi"
