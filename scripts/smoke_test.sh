#!/usr/bin/env bash
# Starts a built AppImage in a clean distro container and checks that it opens.
#
#   scripts/smoke_test.sh <ubuntu|fedora|opensuse|arch> <folder>
#
# <folder> holds one .AppImage. It is started as a normal user on a virtual X
# display, and after LAUNCH_SECONDS it must still be running with its window
# open.
# Uses podman, or docker when podman is not installed.
set -euo pipefail

usage() { echo "Usage: $0 <ubuntu|fedora|opensuse|arch> <folder>" >&2; exit 2; }
[[ $# -eq 2 ]] || usage
distro=$1
files=$(cd "$2" && pwd) || { echo "No such directory: $2" >&2; exit 2; }
launch_seconds=${LAUNCH_SECONDS:-15}

engine=$(command -v podman || command -v docker || true)
[[ -n "$engine" ]] || { echo "Needs podman or docker" >&2; exit 2; }

found=("$files"/*.AppImage)
[[ ${#found[@]} -eq 1 && -f "${found[0]}" ]] || { echo "Expected exactly one .AppImage in $files" >&2; exit 1; }
image_name=$(basename "${found[0]}")

# What a desktop install of each distro already has, plus the virtual display.
case "$distro" in
    ubuntu)
        image=docker.io/library/ubuntu:24.04
        install="export DEBIAN_FRONTEND=noninteractive; apt-get update -qq && apt-get install -y -qq xvfb xauth x11-utils \
            libgl1 libegl1 libgl1-mesa-dri libx11-xcb1 libxcursor1 libxi6 libxrandr2 libxkbcommon-x11-0 >/dev/null"
        ;;
    fedora)
        image=registry.fedoraproject.org/fedora:latest
        install="dnf install -y -q xorg-x11-server-Xvfb xwininfo mesa-libGL mesa-libEGL mesa-dri-drivers \
            libX11-xcb libXcursor libXi libXrandr libxkbcommon-x11"
        ;;
    opensuse)
        image=registry.opensuse.org/opensuse/tumbleweed:latest
        install="zypper --non-interactive --quiet install xorg-x11-server-Xvfb xwininfo shadow Mesa-libGL1 Mesa-libEGL1 \
            Mesa-dri libX11-xcb1 libXcursor1 libXi6 libXrandr2 libxkbcommon-x11-0"
        ;;
    arch)
        image=docker.io/library/archlinux:latest
        install="pacman -Syu --noconfirm --needed -q xorg-server-xvfb xorg-xwininfo mesa libglvnd libx11 libxcursor libxi \
            libxrandr libxkbcommon-x11 >/dev/null"
        ;;
    *) usage ;;
esac

# Runs inside the container as root. $1 = file name, $2 = launch seconds.
read -r -d '' check <<'INNER' || true
set -euo pipefail
file=$1 launch_seconds=$2
install -m 0755 "/b/$file" /opt/app.AppImage
id tester >/dev/null 2>&1 || useradd -m tester
Xvfb :99 -screen 0 1280x800x24 >/dev/null 2>&1 &
sleep 2
# No FUSE in a container; the AppImage runtime unpacks itself instead.
run="cd ~ && DISPLAY=:99 APPIMAGE_EXTRACT_AND_RUN=1 /opt/app.AppImage"

su tester -c "$run" >/tmp/app.log 2>&1 &
pid=$!
for _ in $(seq "$launch_seconds"); do
    if ! kill -0 "$pid" 2>/dev/null; then
        wait "$pid" && rc=0 || rc=$?
        echo "FAIL: app exited after start (status $rc). Output:"
        cat /tmp/app.log
        exit 1
    fi
    sleep 1
done
echo "ok: app still running after ${launch_seconds}s"
if ! DISPLAY=:99 xwininfo -root -tree | grep -q '"xcp-manager"'; then
    echo "FAIL: it opened no window. Output:"
    cat /tmp/app.log
    exit 1
fi
echo "ok: its window is open"
[[ -s /tmp/app.log ]] && { echo "--- app output ---"; cat /tmp/app.log; }
exit 0
INNER

echo "== $distro: $image_name on $image"
"$engine" run --rm --security-opt label=disable \
    -v "$files":/b:ro \
    -e SMOKE_CHECK="$check" \
    "$image" bash -c "$install && bash -c \"\$SMOKE_CHECK\" check \"$image_name\" $launch_seconds" \
    </dev/null 2>&1 | sed 's/^/  /'
