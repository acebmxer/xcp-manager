#!/usr/bin/env bash
# Prepares a Linux machine (a small VM is ideal) as svm-helper, a helper VM for Simple VM
# Manager: it looks after your XCP-ng pool from outside it, through the pool's API.
# Nothing is installed on the servers.
#
# Adapted from helper-vm/setup.sh of Simple VM Manager 1.33.0
# (https://github.com/jpaferreira-git/simple-vm-manager).
# Copyright (c) 2026 The Simple VM Manager authors. MIT license (see LICENSE), no warranty.
#
# Debian 12+, Ubuntu 24.04+, Fedora, Rocky/Alma 9+ or Arch. Run it from an unpacked, signature
# checked release (see the README):   sudo bash setup.sh
# It installs only the files beside it: nothing of the helper is fetched from the internet.
#
# It installs Python and a few tools from your system's packages, then:
#   /opt/svm-helper/          the helper (its Python packages in venv/, at the versions and
#                               checksums in requirements.txt)
#   /usr/local/bin/svm-helper its command, linked from /usr/bin: sudo on Rocky and Alma looks
#                               only there
#   /etc/svm-helper/          config.json and secrets.cred (encrypted; root only)
#   /var/lib/svm-helper/      what it keeps (its log, state, last review)
#   svm-helper.service        the service, as the unprivileged user svm-helper
#   svm-helper-update.path/.service  installs the newest signed release when the app asks
#   /var/lib/svm-helper-update/      how its last update went (written by root)
# and asks its questions (svm-helper setup). Run it again to repair it; your answers stay.
#
# Versions up to 0.2.0 of this helper were called svm-vmhelper. Run on a machine that has one,
# it moves everything over (answers, the pool's password, Claude's sign-in, pinned certificates,
# state), checks that the new service runs, and only then removes the old helper. If anything
# fails the old helper is started again and keeps working. The original Simple VM Manager's own
# helper (also called svm-helper) is never overwritten: setup stops before changing anything.
set -euo pipefail
# an update started by the helper itself runs with its strict umask: the venv would be unreadable to the service
umask 022

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
APP=/opt/svm-helper
LOG=/var/log/svm-helper-setup.log
OLD=svm-vmhelper # this helper's name up to version 0.2.0
# (an older helper asking for this update by itself passes its own name for this variable)
if [[ -n "${SVM_VMHELPER_NO_QUESTIONS:-}" ]]; then SVM_HELPER_NO_QUESTIONS=1; fi
TOTAL=6

# ---------------------------------------------------------------- looks
if [[ -t 1 && "${TERM:-dumb}" != dumb && -z "${NO_COLOR:-}" ]]; then
    B=$'\e[1m'
    D=$'\e[2m'
    R=$'\e[31m'
    G=$'\e[32m'
    Y=$'\e[33m'
    BL=$'\e[1;34m'
    C=$'\e[36m'
    N=$'\e[0m'
    FANCY=1
else
    B=
    D=
    R=
    G=
    Y=
    BL=
    C=
    N=
    FANCY=
fi
# The Linux console's fonts (Debian's Lat15 and Uni2) have neither ✓ nor braille: plain ones there
if [[ "${TERM:-}" == linux ]]; then
    TICK="+"
    CROSS="x"
    # shellcheck disable=SC1003 # the last frame is a backslash
    FRAMES='|/-\'
else
    TICK="✓"
    CROSS="✗"
    FRAMES='⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏'
fi

banner() {
    local title="$1" sub="$2" w=$((${#2} > ${#1} ? ${#2} : ${#1}))
    w=$((w + 6))
    local line
    line=$(printf '─%.0s' $(seq 1 "$w"))
    echo
    echo "  ${BL}╭${line}╮${N}"
    printf "  ${BL}│${N}   ${B}%-*s${N}${BL}│${N}\n" $((w - 3)) "$title"
    printf "  ${BL}│${N}   ${D}%-*s${N}${BL}│${N}\n" $((w - 3)) "$sub"
    echo "  ${BL}╰${line}╯${N}"
}
step() {
    echo
    echo "  ${BL}[$1/$TOTAL]${N} ${B}$2${N}"
}
ok() { echo "        ${G}${TICK}${N} $*"; }
warn() { echo "        ${Y}!${N} $*"; }
fail() { echo "        ${R}${CROSS}${N} $*"; }
info() { echo "        ${C}›${N} $*"; }
note() { echo "$*" | fold -s -w 74 | sed "s/^/          ${D}/; s/\$/${N}/"; }
die() {
    fail "$*"
    echo
    echo "  ${D}What it did is in $LOG${N}"
    echo; exit 1
}

# run "text" command...: a spinner while it works, its output in the log; ok or fail after
run() {
    local text="$1"; shift
    echo "--- $(date '+%F %T') $text: $*" >>"$LOG"
    "$@" >>"$LOG" 2>&1 &
    local pid=$! i=0
    if [[ -n "$FANCY" ]]; then
        while kill -0 "$pid" 2>/dev/null; do
            printf "\r        ${C}%s${N} %s " "${FRAMES:i++%${#FRAMES}:1}" "$text"
            sleep 0.1
        done
        printf "\r\e[K"
    fi
    if wait "$pid"; then
        ok "$text"
    else
        fail "$text"
        echo "${D}"
        tail -n 8 "$LOG" | sed 's/^/          /'
        echo -n "${N}"
        return 1
    fi
}

ask_yes() { # ask_yes "question" default(y/n)
    local a
    while true; do
        read -r -p "        ${C}?${N} $1 ${D}(y/n) [$2]${N}: " a </dev/tty || a=""
        a="${a:-$2}"
        case "${a,,}" in y | yes | s | sim) return 0 ;; n | no | nao | não) return 1 ;; esac
    done
}

trap 'echo; fail "Stopped."; exit 130' INT

banner "svm-helper" "looks after your XCP-ng pool from this machine"
note "This prepares this machine: a few packages, the helper and its service. Then it asks about your pool, where alerts go and Claude. Enter takes what's in [brackets]."

# ---------------------------------------------------------------- 1. this machine
step 1 "This machine"
[[ $EUID -eq 0 ]] || die "Run it as root: sudo bash $0"
: >"$LOG"
chmod 600 "$LOG"
command -v systemctl >/dev/null && [[ -d /run/systemd/system ]] || die "It needs systemd, and this machine doesn't run it."
# shellcheck source=/dev/null
. /etc/os-release
ok "${PRETTY_NAME:-$ID} · $(uname -m) · $(hostname)"
# The original's own helper has these names too, and its settings (in plain text) are not ours.
if [[ -e /etc/svm-helper/secrets.json || (-e /opt/svm-helper && ! -e /opt/svm-helper/release-signers) ]]; then
    fail "The helper of the original Simple VM Manager is installed here (in /opt/svm-helper)."
    note "This one is not installed over it, and nothing was changed. To use this one, remove the original's first (its settings are not carried over), or install this on another VM."
    echo; exit 1
fi
OLD_HERE=
for p in /opt/$OLD /etc/$OLD /var/lib/$OLD "/etc/systemd/system/$OLD.service"; do [[ -e $p ]] && OLD_HERE=1; done
if [[ -n "$OLD_HERE" && -e /etc/svm-helper/config.json && ! -e /var/lib/svm-helper/.moving ]]; then
    fail "Both $OLD and svm-helper have settings here."
    note "Setup doesn't guess which to keep, and nothing was changed. Remove the one you don't want (/etc/$OLD or /etc/svm-helper, with its other folders), then run it again."
    echo; exit 1
fi
[[ -z "$OLD_HERE" ]] || info "Found $OLD, this helper under its old name: it moves over to svm-helper"
if [[ "${ID:-}" == ubuntu ]] && ! printf '%s\n24.04\n' "${VERSION_ID:-0}" | sort -V -C -r; then
    die "Ubuntu ${VERSION_ID:-?} is too old (it can't encrypt the password): use 24.04 or newer."
fi
case " ${ID:-} ${ID_LIKE:-} " in
    *" debian "* | *" ubuntu "*) PM=apt ;;
    *" fedora "* | *" rhel "* | *" centos "*) PM=dnf ;;
    *" arch "*) PM=pacman ;;
    *) die "This system ($ID) isn't one it knows: use Debian, Ubuntu, Fedora, Rocky/Alma or Arch." ;;
esac
if [[ "$(cat /sys/hypervisor/type 2>/dev/null)" == xen ]]; then
    ok "A VM on Xen: it can find itself in the pool"
else
    info "Not a Xen VM: fine, it looks after the pool from outside"
fi
for site in github.com pypi.org downloads.claude.ai api.anthropic.com; do
    if curl -sS -m 8 -o /dev/null "https://$site" 2>>"$LOG"; then
        ok "Reaches $site"
    else
        case $site in
            downloads.claude.ai | api.anthropic.com) warn "Doesn't reach $site: Claude won't work from here" ;;
            *) die "Doesn't reach $site: check this machine's internet." ;;
        esac
    fi
done
free_kb=$(df -Pk /opt | awk 'NR==2 {print $4}')
((free_kb > 600000)) || die "Only $((free_kb / 1024)) MB free on /opt: it needs about 600 MB."
ok "$((free_kb / 1024)) MB free"
tz=$(timedatectl show -p Timezone --value 2>/dev/null || echo UTC)
info "Time zone: ${B}$tz${N}  ${D}(the weekly review and the daily check go by it)${N}"
if [[ ("$tz" == "UTC" || "$tz" == "Etc/UTC") && -z "${SVM_HELPER_NO_QUESTIONS:-}" ]]; then
    read -r -p "        ${C}?${N} Your time zone ${D}(like America/Sao_Paulo; Enter keeps UTC)${N}: " newtz </dev/tty || newtz=""
    if [[ -n "$newtz" ]]; then
        if timedatectl set-timezone "$newtz" 2>>"$LOG"; then
            ok "Time zone: $newtz"
        else
            warn "Couldn't set $newtz (see 'timedatectl list-timezones')"
        fi
    fi
fi

# ---------------------------------------------------------------- 2. what it needs
step 2 "Installing what it needs"
# the tools for the TPM, when the VM has one
tpm=""
[[ -e /dev/tpmrm0 ]] && tpm=1
case $PM in
    apt)
        export DEBIAN_FRONTEND=noninteractive
        run "Refreshing the package lists" apt-get update -q || die "apt-get update failed."
        run "Python and the rest" apt-get install -y -q python3 python3-venv ca-certificates curl openssh-client gnupg ${tpm:+tpm2-tools} || die "The packages couldn't be installed."
        if apt-cache show xe-guest-utilities >/dev/null 2>&1; then
            run "XCP-ng's guest tools (the pool sees this VM's address)" apt-get install -y -q xe-guest-utilities || warn "Skipped the guest tools"
        fi
        systemctl enable --now systemd-timesyncd >>"$LOG" 2>&1 || true
        ;;
    dnf)
        # Rocky and Alma 9 may have curl-minimal, which is enough, and the full curl conflicts with it
        curl=curl
        command -v curl >/dev/null && curl=""
        run "Python and the rest" dnf install -y -q python3 ca-certificates ${curl:+curl} openssh-clients gnupg2 ${tpm:+tpm2-tss} || die "The packages couldn't be installed."
        systemctl enable --now chronyd >>"$LOG" 2>&1 || true
        ;;
    pacman)
        run "Python and the rest" pacman -Sy --noconfirm --needed python ca-certificates curl openssh gnupg ${tpm:+tpm2-tss} || die "The packages couldn't be installed."
        systemctl enable --now systemd-timesyncd >>"$LOG" 2>&1 || true
        ;;
esac
command -v systemd-creds >/dev/null || die "This system's systemd has no systemd-creds: it can't encrypt the password."
new_enough() { "$1" -c 'import sys; sys.exit(0 if sys.version_info >= (3, 10) else 1)' 2>/dev/null; }
PY=""
for p in python3 python3.13 python3.12 python3.11 python3.10; do
    command -v "$p" >/dev/null && new_enough "$(command -v "$p")" && {
        PY=$(command -v "$p"); break
    }
done
if [[ -z "$PY" && $PM == dnf ]]; then
    run "Python 3.11 (the system's own is older)" dnf install -y -q python3.11 && PY=$(command -v python3.11) || true
fi
[[ -n "$PY" ]] || die "It needs Python 3.10 or newer; this system has $(python3 -V 2>&1). Use Debian 12, Ubuntu 24.04 or newer."
ok "$("$PY" -V)"

getent group svm-helper >/dev/null || groupadd --system svm-helper
if ! id svm-helper >/dev/null 2>&1; then
    useradd --system --gid svm-helper --home-dir /var/lib/svm-helper --no-create-home --shell /usr/sbin/nologin svm-helper
    ok "User svm-helper (the service runs as it, without root)"
fi
install -d -m 0755 "$APP"
install -d -m 0750 -o root -g svm-helper /etc/svm-helper
install -d -m 0700 -o svm-helper -g svm-helper /var/lib/svm-helper
install -d -m 0750 -o root -g svm-helper /var/lib/svm-helper-update # root's: how an update went
# set up again, it goes back to work: Unregister left this file
rm -f /var/lib/svm-helper/unregistered

# its files: only those beside this script
for f in svm-helper.py svm-helper.service svm-helper-update.service svm-helper-update.path VERSION release-signers pool-CLAUDE.md requirements.txt requirements-build.txt LICENSE; do
    [[ -f "$HERE/$f" ]] || die "$f isn't beside setup.sh: run it from an unpacked release."
    install -m 0644 "$HERE/$f" "$APP/$f.new"
    mv -f "$APP/$f.new" "$APP/$f"
done
chmod 0755 "$APP/svm-helper.py"
ok "The helper, from $HERE"

if [[ ! -x "$APP/venv/bin/python" ]]; then
    run "Its own Python environment" "$PY" -m venv "$APP/venv" || die "Couldn't make the Python environment."
fi
# every package at its version and checksum; the build tools first, so pip fetches no others
pip() { "$APP/venv/bin/pip" install -q --require-hashes "$@"; }
run "The tools that build Python packages" pip -r "$APP/requirements-build.txt" || die "Couldn't install the Python packages."
run "Its Python packages (checked against their checksums)" pip --no-build-isolation -r "$APP/requirements.txt" || die "Couldn't install the Python packages."

# Moves an install of the old name over. The old service stops only while its files are copied;
# the new one has to run before anything of the old is removed, and if it doesn't, the old one
# is started again.
move_from_old() {
    local was_active="" was_enabled="" i restarts
    systemctl is-active --quiet "$OLD" && was_active=1
    systemctl is-enabled --quiet "$OLD" 2>/dev/null && was_enabled=1
    undo() {
        systemctl stop svm-helper >>"$LOG" 2>&1 || true
        systemctl disable svm-helper >>"$LOG" 2>&1 || true
        find /etc/svm-helper /var/lib/svm-helper /var/lib/svm-helper-update -mindepth 1 -delete 2>>"$LOG" || true
        [[ -z "$was_active" ]] || systemctl start "$OLD" >>"$LOG" 2>&1 || true
        fail "$1"
        note "The old helper ($OLD) is as it was, and nothing of it was removed. What happened is in $LOG."
        return 1
    }
    # (a copy a stopped earlier run left is thrown away: the old one is where the answers are)
    touch /var/lib/svm-helper/.moving
    find /etc/svm-helper /var/lib/svm-helper-update -mindepth 1 -delete
    find /var/lib/svm-helper -mindepth 1 ! -name .moving -delete
    [[ -z "$was_active" ]] || systemctl stop "$OLD" >>"$LOG" 2>&1 || {
        undo "Couldn't stop $OLD."; return 1
    }
    if [[ -d /etc/$OLD ]]; then cp -a "/etc/$OLD/." /etc/svm-helper/ >>"$LOG" 2>&1 || {
        undo "Couldn't copy /etc/$OLD."; return 1
    }; fi
    if [[ -d /var/lib/$OLD ]]; then cp -a "/var/lib/$OLD/." /var/lib/svm-helper/ >>"$LOG" 2>&1 || {
        undo "Couldn't copy /var/lib/$OLD."; return 1
    }; fi
    if [[ -d /var/lib/$OLD-update ]]; then cp -a "/var/lib/$OLD-update/." /var/lib/svm-helper-update/ >>"$LOG" 2>&1 || {
        undo "Couldn't copy /var/lib/$OLD-update."; return 1
    }; fi
    chgrp -R svm-helper /etc/svm-helper /var/lib/svm-helper-update >>"$LOG" 2>&1 || {
        undo "Couldn't set who owns the copied files."; return 1
    }
    chown -R svm-helper:svm-helper /var/lib/svm-helper >>"$LOG" 2>&1 || {
        undo "Couldn't set who owns the copied files."; return 1
    }
    # what points at the old folders (Claude Code's links and settings) points at the new ones
    find /var/lib/svm-helper -type l | while read -r l; do
        t=$(readlink "$l")
        [[ $t == /var/lib/$OLD/* || $t == /var/lib/$OLD ]] && ln -sfn "/var/lib/svm-helper${t#/var/lib/"$OLD"}" "$l"
    done
    { find /etc/svm-helper /var/lib/svm-helper -xdev -type f -size -1M ! -path '*/versions/*' -print0 \
        | xargs -0 grep -IlZ -e "$OLD" 2>/dev/null | xargs -0 -r sed -i -e "s#/var/lib/$OLD#/var/lib/svm-helper#g" -e "s#/etc/$OLD#/etc/svm-helper#g" -e "s#/opt/$OLD#/opt/svm-helper#g"; } >>"$LOG" 2>&1 || true
    ok "Its answers, secrets, certificates and state are copied"
    if [[ -n "$was_active" ]]; then
        systemctl enable --now svm-helper >>"$LOG" 2>&1 || {
            undo "The new service didn't start."; return 1
        }
        for i in 1 2 3 4 5 6 7 8 9 10; do
            sleep 1
            systemctl is-active --quiet svm-helper || break
        done
        restarts=$(systemctl show -p NRestarts --value svm-helper 2>/dev/null || echo 0)
        if ! systemctl is-active --quiet svm-helper || [[ "${restarts:-0}" != 0 ]]; then
            journalctl -u svm-helper -n 15 --no-pager >>"$LOG" 2>&1 || true
            undo "The new service doesn't stay up."; return 1
        fi
        ok "svm-helper runs"
    elif [[ -n "$was_enabled" ]]; then
        systemctl enable svm-helper >>"$LOG" 2>&1 || true
    fi
    # now the old one goes: its units, command, user and folders (and the old name's update unit
    # may be what is running this: it is only taken out of the way, not stopped)
    systemctl disable --now "$OLD-update.path" >>"$LOG" 2>&1 || true
    systemctl disable "$OLD" >>"$LOG" 2>&1 || true
    rm -f "/etc/systemd/system/$OLD.service" "/etc/systemd/system/$OLD-update.service" "/etc/systemd/system/$OLD-update.path"
    systemctl daemon-reload
    systemctl reset-failed "$OLD" "$OLD-update" >>"$LOG" 2>&1 || true
    rm -f "/usr/local/bin/$OLD" "/usr/bin/$OLD" "/var/log/$OLD-setup.log"
    rm -rf "/opt/${OLD:?}" "/etc/${OLD:?}" "/var/lib/${OLD:?}" "/var/lib/${OLD:?}-update"
    userdel "$OLD" >>"$LOG" 2>&1 || true
    getent group "$OLD" >/dev/null && groupdel "$OLD" >>"$LOG" 2>&1 || true
    # the pool/CLAUDE.md that setup wrote for an administrator names the old command
    for f in /root/pool/CLAUDE.md /home/*/pool/CLAUDE.md; do
        [[ -f $f ]] && grep -q "$OLD" "$f" && sed -i "s/$OLD/svm-helper/g" "$f"
    done
    rm -f /var/lib/svm-helper/.moving
    ok "$OLD is gone: svm-helper took its place"
}

# 0.2.0 had svm-helper as a link to its own command: writing through it would overwrite that
[[ -L /usr/local/bin/svm-helper ]] && rm -f /usr/local/bin/svm-helper
cat >/usr/local/bin/svm-helper <<EOF
#!/bin/sh
exec $APP/venv/bin/python $APP/svm-helper.py "\$@"
EOF
chmod 0755 /usr/local/bin/svm-helper
# sudo on Rocky and Alma doesn't look in /usr/local/bin
if [[ -e /usr/bin/svm-helper && ! -L /usr/bin/svm-helper ]]; then
    warn "/usr/bin/svm-helper is another program: left as it is"
else
    ln -sfn /usr/local/bin/svm-helper /usr/bin/svm-helper
fi
for u in svm-helper.service svm-helper-update.service svm-helper-update.path; do
    install -m 0644 "$APP/$u" "/etc/systemd/system/$u"
done
systemctl daemon-reload
systemctl enable --now svm-helper-update.path >>"$LOG" 2>&1 || warn "Couldn't turn on its updates from the app"
if [[ -n "$OLD_HERE" ]]; then
    move_from_old || {
        echo; exit 1
    }
else
    systemctl try-restart svm-helper >>"$LOG" 2>&1 || true
fi
ok "Its command (svm-helper), its service, and its updates from the app"
version=$(/usr/local/bin/svm-helper version 2>>"$LOG" || echo "?")
ok "svm-helper $version"

# ---------------------------------------------------------------- 3 to 7: the questions
if [[ -n "${SVM_HELPER_NO_QUESTIONS:-}" ]]; then
    echo
    info "Questions skipped: run ${B}sudo svm-helper setup${N} when you're ready."
    echo
    exit 0
fi
exec /usr/local/bin/svm-helper setup --from-installer </dev/tty
