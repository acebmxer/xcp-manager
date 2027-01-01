#!/usr/bin/env bash
# Makes the .deb for Debian and Ubuntu from a finished release build:
#
#   cargo build --release --locked
#   packaging/build_deb.sh <version> <output folder>
#
# <version> is 1.2.3, or 1.2.3-beta.4 for a beta (which sorts before 1.2.3).
# Run it on Debian 12, the oldest distro the package is for, as the build system sets
# the glibc it needs. Needs dpkg-dev and desktop-file-utils.
set -euo pipefail

[[ $# -eq 2 ]] || {
    echo "Usage: $0 <version> <output folder>" >&2; exit 2
}
version=$1
mkdir -p "$2"
out=$(cd "$2" && pwd)
cd "$(dirname "$0")/.."

name=xcp-manager
arch=$(dpkg --print-architecture)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
root=$work/root

install -Dpm755 target/release/$name "$root/usr/bin/$name"
install -Dpm644 packaging/$name.desktop "$root/usr/share/applications/$name.desktop"
install -Dpm644 packaging/$name.svg "$root/usr/share/icons/hicolor/scalable/apps/$name.svg"
install -Dpm644 README.md "$root/usr/share/doc/$name/README.md"
{
    cat LICENSE
    printf '\n----\n\nThe Inter font built into the program:\n\n'
    cat assets/fonts/LICENSE-Inter.txt
    printf '\n----\n\nThe icon font built into the program (for the terminal):\n\n'
    cat assets/fonts/LICENSE-NerdFontsSymbols.txt
} >"$root/usr/share/doc/$name/copyright"
chmod 644 "$root/usr/share/doc/$name/copyright"
desktop-file-validate "$root/usr/share/applications/$name.desktop"

# The libraries it is linked with, found by dpkg-shlibdeps (which wants a
# debian/control to read).
mkdir -p "$work/debian"
printf 'Source: %s\n\nPackage: %s\nArchitecture: any\n' "$name" "$name" >"$work/debian/control"
linked=$(cd "$work" && dpkg-shlibdeps -O --ignore-missing-info "root/usr/bin/$name" | sed -n 's/^shlibs:Depends=//p')
[[ -n "$linked" ]] || {
    echo "dpkg-shlibdeps found no libraries" >&2; exit 1
}

# Loaded while the program runs, so dpkg-shlibdeps cannot see them.
loaded="libxkbcommon0, libxkbcommon-x11-0, libwayland-client0, libwayland-cursor0, libwayland-egl1,
 libx11-6, libx11-xcb1, libxcursor1, libxrandr2, libxi6, libvulkan1, libegl1, libgl1,
 libgl1-mesa-dri, mesa-vulkan-drivers, libfontconfig1, hicolor-icon-theme"

mkdir -p "$root/DEBIAN"
cat >"$root/DEBIAN/control" <<CONTROL
Package: $name
Version: ${version/-/\~}
Architecture: $arch
Maintainer: acebmxer <acebmxer@users.noreply.github.com>
Installed-Size: $(du -sk --exclude=DEBIAN "$root" | cut -f1)
Depends: $linked,
 $loaded
Section: admin
Priority: optional
Homepage: https://github.com/acebmxer/xcp-manager
Description: Desktop console for XCP-ng pools
 Browse the servers and virtual machines of XCP-ng pools, use their consoles,
 and start, shut down, reboot or suspend them.
CONTROL

# (no ~ in the file's name: GitHub would change it, and SHA256SUMS would not match)
dpkg-deb --root-owner-group --build "$root" "$out/${name}_${version}_$arch.deb"
