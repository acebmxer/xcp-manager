#!/usr/bin/env bash
# Build xcp-manager and install it for the current user (no root needed):
#   ~/.local/bin/xcp-manager, a launcher entry and an icon.
# On Arch / Omarchy, `makepkg -si` (see PKGBUILD) installs it system-wide instead.
#
#   ./install.sh            build and install
#   ./install.sh --uninstall remove it again
set -euo pipefail

cd "$(dirname "$0")"
BIN="$HOME/.local/bin"
APPS="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
ICONS="${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor/scalable/apps"

if [[ "${1:-}" == "--uninstall" ]]; then
    rm -f "$BIN/xcp-manager" "$APPS/xcp-manager.desktop" "$ICONS/xcp-manager.svg"
    echo "Removed xcp-manager."
    exit 0
fi

if [[ -x ./xcp-manager && ! -f Cargo.toml ]]; then
    SRC=./xcp-manager # prebuilt release archive: nothing to build
else
    if ! command -v cargo >/dev/null 2>&1; then
        echo "Rust isn't installed. On Arch / Omarchy:  sudo pacman -S --needed rust pkgconf openssl"
        exit 1
    fi
    cargo build --release --locked
    SRC=target/release/xcp-manager
fi

install -Dm755 "$SRC" "$BIN/xcp-manager"
install -Dm644 packaging/xcp-manager.desktop "$APPS/xcp-manager.desktop"
install -Dm644 packaging/xcp-manager.svg "$ICONS/xcp-manager.svg"
# point the launcher at the user copy, in case ~/.local/bin isn't on PATH
sed -i "s|^Exec=.*|Exec=$BIN/xcp-manager|" "$APPS/xcp-manager.desktop"
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$APPS" || true
command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -q -t "${ICONS%/scalable/apps}" || true

echo "Installed. Start it from your app launcher (Super + Space on Omarchy) or run: xcp-manager"
