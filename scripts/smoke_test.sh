#!/usr/bin/env bash
# Installs a built package (or takes an AppImage) in a clean distro container
# and checks that the app opens.
#
#   scripts/smoke_test.sh <distro> <file>
#
# <distro> is ubuntu:24.04, debian:13, fedora:44, opensuse, arch…; <file> is an
# .AppImage, .rpm, .deb or .pkg.tar.zst. A package is installed with the
# distro's own package manager and nothing the app needs beside it, so a
# missing dependency shows. The app is started as a normal user on a virtual X
# display, and after LAUNCH_SECONDS it must still be running with its window
# open. It must be in the app menu, too: a package puts it there, and the
# AppImage does it by itself.
# Uses podman, or docker when podman is not installed.
set -euo pipefail

usage() {
    echo "Usage: $0 <distro[:version]> <file>" >&2; exit 2
}
[[ $# -eq 2 ]] || usage
distro=$1
[[ -f "$2" ]] || {
    echo "No such file: $2" >&2; exit 2
}
folder=$(cd "$(dirname "$2")" && pwd)
file=$(basename "$2")
launch_seconds=${LAUNCH_SECONDS:-15}

engine=$(command -v podman || command -v docker || true)
[[ -n "$engine" ]] || {
    echo "Needs podman or docker" >&2; exit 2
}

case "$file" in
    *.AppImage) kind=appimage ;;
    *.rpm | *.deb | *.pkg.tar.zst) kind=package ;;
    *) usage ;;
esac

# For each distro: the virtual display; what a desktop install already has,
# which an AppImage counts on (not the xkbcommon libraries: the AppImage has its own,
# and a computer without it must still open it); how a package file is installed and removed.
version=${distro#*:}
[[ "$version" != "$distro" ]] || version=latest
case "$distro" in
    ubuntu* | debian*)
        image=docker.io/library/${distro%%:*}:$version
        tools="export DEBIAN_FRONTEND=noninteractive; apt-get update -qq && apt-get install -y -qq --no-install-recommends \
            xvfb x11-utils desktop-file-utils >/dev/null"
        desktop="apt-get install -y -qq --no-install-recommends libgl1 libegl1 libgl1-mesa-dri libx11-xcb1 libxcursor1 libxi6 \
            libxrandr2 >/dev/null"
        package="apt-get install -y -qq --no-install-recommends \"/b/$file\" >/dev/null"
        remove="apt-get remove -y -qq xcp-manager >/dev/null"
        ;;
    fedora*)
        image=registry.fedoraproject.org/fedora:$version
        tools="dnf install -y -q xorg-x11-server-Xvfb xwininfo desktop-file-utils"
        desktop="dnf install -y -q mesa-libGL mesa-libEGL mesa-dri-drivers libX11-xcb libXcursor libXi libXrandr"
        package="dnf install -y -q --setopt=install_weak_deps=False \"/b/$file\""
        remove="dnf remove -y -q xcp-manager"
        ;;
    opensuse)
        image=registry.opensuse.org/opensuse/tumbleweed:latest
        tools="zypper --non-interactive --quiet install xorg-x11-server-Xvfb xwininfo shadow desktop-file-utils"
        desktop="zypper --non-interactive --quiet install Mesa-libGL1 Mesa-libEGL1 Mesa-dri libX11-xcb1 libXcursor1 libXi6 \
            libXrandr2"
        package="false" remove="false"
        ;;
    arch)
        image=docker.io/library/archlinux:latest
        tools="pacman -Syu --noconfirm --needed -q xorg-server-xvfb xorg-xwininfo desktop-file-utils >/dev/null"
        desktop="pacman -S --noconfirm --needed -q mesa libglvnd libx11 libxcursor libxi libxrandr >/dev/null"
        package="pacman -U --noconfirm \"/b/$file\" >/dev/null"
        remove="pacman -R --noconfirm xcp-manager >/dev/null"
        ;;
    *) usage ;;
esac
[[ $kind == package ]] && install=$package || install=$desktop

# Runs inside the container as root. $1 = kind, $2 = file name, $3 = launch seconds.
read -r -d '' check <<'INNER' || true
set -euo pipefail
kind=$1 file=$2 launch_seconds=$3
fail() { echo "FAIL: $*"; [[ ! -s /tmp/app.log ]] || { echo "--- app output ---"; cat /tmp/app.log; }; exit 1; }

id tester >/dev/null 2>&1 || useradd -m tester
Xvfb :99 -screen 0 1280x800x24 >/dev/null 2>&1 &
sleep 2

# Starts "$1" as the user, waits, and checks its window; then ends it.
opens() {
    su tester -c "cd ~ && DISPLAY=:99 APPIMAGE_EXTRACT_AND_RUN=1 '$1'" >/tmp/app.log 2>&1 &
    local pid=$! rc
    for _ in $(seq "$launch_seconds"); do
        if ! kill -0 "$pid" 2>/dev/null; then
            wait "$pid" && rc=0 || rc=$?
            fail "the app exited after start (status $rc)"
        fi
        sleep 1
    done
    DISPLAY=:99 xwininfo -root -tree | grep -q '"xcp-manager"' || fail "it opened no window"
    echo "ok: running after ${launch_seconds}s, its window open"
    # (a clean container has no pkill; in an AppImage the program is started as AppRun)
    for p in /proc/[0-9]*; do
        case "$(cat "$p/comm" 2>/dev/null)" in xcp-manager | AppRun) kill "${p#/proc/}" ;; esac
    done
    for _ in $(seq 20); do
        kill -0 "$pid" 2>/dev/null || return 0
        sleep 0.5
    done
    fail "it didn't end when told to"
}

if [[ $kind == package ]]; then
    [[ -z "$(ldd /usr/bin/xcp-manager | grep 'not found')" ]] || fail "libraries missing: $(ldd /usr/bin/xcp-manager | grep 'not found')"
    opens /usr/bin/xcp-manager
    desktop-file-validate /usr/share/applications/xcp-manager.desktop || fail "its menu entry isn't valid"
    [[ -s /usr/share/icons/hicolor/scalable/apps/xcp-manager.svg ]] || fail "it has no icon"
    echo "ok: in the app menu"
    exit 0
fi

# No FUSE in a container; the AppImage runtime unpacks itself instead.
entry=/home/tester/.local/share/applications/xcp-manager.desktop
in_menu() {
    [[ -f "$entry" ]] || fail "it isn't in the app menu"
    desktop-file-validate "$entry" || fail "its menu entry isn't valid"
    grep -qxF "TryExec=$1" "$entry" || fail "its menu entry doesn't start $1: $(cat "$entry")"
    [[ -s "$(sed -n 's/^Icon=//p' "$entry")" ]] || fail "its menu entry's icon isn't there"
    echo "ok: in the app menu, starting $1"
}
install -m 0755 "/b/$file" /opt/app.AppImage
opens /opt/app.AppImage
in_menu /opt/app.AppImage
# moved somewhere else (with a space in it): the entry follows
mkdir -p "/opt/my apps"
mv /opt/app.AppImage "/opt/my apps/$file"
opens "/opt/my apps/$file"
in_menu "/opt/my apps/$file"
INNER

echo "== $distro: $file on $image"
"$engine" run --rm --security-opt label=disable \
    -v "$folder":/b:ro \
    -e SMOKE_CHECK="$check" \
    "$image" bash -c "set -e; { $tools; }; { $install; }; bash -c \"\$SMOKE_CHECK\" check $kind \"$file\" $launch_seconds; \
        if [ $kind = package ]; then { $remove; }; [ ! -e /usr/bin/xcp-manager ]; echo 'ok: removed again'; fi" \
    </dev/null 2>&1 | sed 's/^/  /'
