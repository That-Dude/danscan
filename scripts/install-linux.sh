#!/bin/sh
# Installs a finished `npm run tauri build` for the current user, without root.
# To install for everyone, use the .deb in src-tauri/target/release/bundle/deb.
set -eu
cd "$(dirname "$0")/.."
data="${XDG_DATA_HOME:-$HOME/.local/share}"

install -Dm755 src-tauri/target/release/danscan "$HOME/.local/bin/danscan"
install -Dm644 src-tauri/icons/128x128.png "$data/icons/hicolor/128x128/apps/danscan.png"
install -Dm644 src-tauri/icons/128x128@2x.png "$data/icons/hicolor/256x256/apps/danscan.png"
install -Dm644 src-tauri/icons/icon.png "$data/icons/hicolor/512x512/apps/danscan.png"
mkdir -p "$data/applications"
cat > "$data/applications/danscan.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=DanScan
Comment=Scan the local network
Exec=$HOME/.local/bin/danscan
Icon=danscan
Terminal=false
Categories=Network;
StartupWMClass=danscan
EOF
update-desktop-database "$data/applications" 2>/dev/null || true
# An existing icon cache hides new icons until it is rebuilt.
gtk-update-icon-cache -qtf "$data/icons/hicolor" 2>/dev/null || touch "$data/icons/hicolor"
echo "Installed DanScan to $HOME/.local/bin/danscan"
