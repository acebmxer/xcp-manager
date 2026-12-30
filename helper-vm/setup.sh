#!/usr/bin/env bash
# Prepares a Linux machine (a small VM is ideal) as svm-vmhelper, a helper VM for Simple VM
# Manager: it looks after your XenServer / XCP-ng pool from outside it, through the pool's API.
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
#   /opt/svm-vmhelper/          the helper (its Python packages in venv/, at the versions and
#                               checksums in requirements.txt)
#   /usr/local/bin/svm-vmhelper its command (and svm-helper, the name the desktop app's hints use),
#                               linked from /usr/bin: sudo on Rocky and Alma looks only there
#   /etc/svm-vmhelper/          config.json and secrets.cred (encrypted; root only)
#   /var/lib/svm-vmhelper/      what it keeps (its log, state, last review)
#   svm-vmhelper.service        the service, as the unprivileged user svm-vmhelper
#   svm-vmhelper-update.path/.service  installs the newest signed release when the app asks
#   /var/lib/svm-vmhelper-update/      how its last update went (written by root)
# and asks its questions (svm-vmhelper setup). Run it again to repair it; your answers stay.
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
APP=/opt/svm-vmhelper
LOG=/var/log/svm-vmhelper-setup.log
TOTAL=6

# ---------------------------------------------------------------- looks
if [[ -t 1 && "${TERM:-dumb}" != dumb && -z "${NO_COLOR:-}" ]]; then
  B=$'\e[1m'; D=$'\e[2m'; R=$'\e[31m'; G=$'\e[32m'; Y=$'\e[33m'; BL=$'\e[1;34m'; C=$'\e[36m'; N=$'\e[0m'; FANCY=1
else
  B=; D=; R=; G=; Y=; BL=; C=; N=; FANCY=
fi
# The Linux console's fonts (Debian's Lat15 and Uni2) have neither ✓ nor braille: plain ones there
if [[ "${TERM:-}" == linux ]]; then
  TICK="+"; CROSS="x"; FRAMES='|/-\'
else
  TICK="✓"; CROSS="✗"; FRAMES='⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏'
fi

banner() {
  local title="$1" sub="$2" w=$(( ${#2} > ${#1} ? ${#2} : ${#1} ))
  w=$((w + 6))
  local line; line=$(printf '─%.0s' $(seq 1 "$w"))
  echo
  echo "  ${BL}╭${line}╮${N}"
  printf "  ${BL}│${N}   ${B}%-*s${N}${BL}│${N}\n" $((w - 3)) "$title"
  printf "  ${BL}│${N}   ${D}%-*s${N}${BL}│${N}\n" $((w - 3)) "$sub"
  echo "  ${BL}╰${line}╯${N}"
}
step() { echo; echo "  ${BL}[$1/$TOTAL]${N} ${B}$2${N}"; }
ok()   { echo "        ${G}${TICK}${N} $*"; }
warn() { echo "        ${Y}!${N} $*"; }
fail() { echo "        ${R}${CROSS}${N} $*"; }
info() { echo "        ${C}›${N} $*"; }
note() { echo "$*" | fold -s -w 74 | sed "s/^/          ${D}/; s/\$/${N}/"; }
die()  { fail "$*"; echo; echo "  ${D}What it did is in $LOG${N}"; echo; exit 1; }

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
    echo "${D}"; tail -n 8 "$LOG" | sed 's/^/          /'; echo -n "${N}"
    return 1
  fi
}

ask_yes() {  # ask_yes "question" default(y/n)
  local a
  while true; do
    read -r -p "        ${C}?${N} $1 ${D}(y/n) [$2]${N}: " a </dev/tty || a=""
    a="${a:-$2}"
    case "${a,,}" in y|yes|s|sim) return 0 ;; n|no|nao|não) return 1 ;; esac
  done
}

trap 'echo; fail "Stopped."; exit 130' INT

banner "svm-vmhelper" "looks after your XenServer pool from this machine"
note "This prepares this machine: a few packages, the helper and its service. Then it asks about your pool, where alerts go and Claude. Enter takes what's in [brackets]."

# ---------------------------------------------------------------- 1. this machine
step 1 "This machine"
[[ $EUID -eq 0 ]] || die "Run it as root: sudo bash $0"
: >"$LOG"; chmod 600 "$LOG"
command -v systemctl >/dev/null && [[ -d /run/systemd/system ]] || die "It needs systemd, and this machine doesn't run it."
. /etc/os-release
ok "${PRETTY_NAME:-$ID} · $(uname -m) · $(hostname)"
if [[ "${ID:-}" == ubuntu ]] && ! printf '%s\n24.04\n' "${VERSION_ID:-0}" | sort -V -C -r; then
  die "Ubuntu ${VERSION_ID:-?} is too old (it can't encrypt the password): use 24.04 or newer."
fi
case " ${ID:-} ${ID_LIKE:-} " in
  *" debian "*|*" ubuntu "*) PM=apt ;;
  *" fedora "*|*" rhel "*|*" centos "*) PM=dnf ;;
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
      downloads.claude.ai|api.anthropic.com) warn "Doesn't reach $site: Claude won't work from here" ;;
      *) die "Doesn't reach $site: check this machine's internet." ;;
    esac
  fi
done
free_kb=$(df -Pk /opt | awk 'NR==2 {print $4}')
(( free_kb > 600000 )) && ok "$((free_kb / 1024)) MB free" || die "Only $((free_kb / 1024)) MB free on /opt: it needs about 600 MB."
tz=$(timedatectl show -p Timezone --value 2>/dev/null || echo UTC)
info "Time zone: ${B}$tz${N}  ${D}(the weekly review and the daily check go by it)${N}"
if [[ ( "$tz" == "UTC" || "$tz" == "Etc/UTC" ) && -z "${SVM_VMHELPER_NO_QUESTIONS:-}" ]]; then
  read -r -p "        ${C}?${N} Your time zone ${D}(like America/Sao_Paulo; Enter keeps UTC)${N}: " newtz </dev/tty || newtz=""
  if [[ -n "$newtz" ]]; then
    timedatectl set-timezone "$newtz" 2>>"$LOG" && ok "Time zone: $newtz" || warn "Couldn't set $newtz (see 'timedatectl list-timezones')"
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
      run "XenServer's guest tools (the pool sees this VM's address)" apt-get install -y -q xe-guest-utilities || warn "Skipped the guest tools"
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
  command -v "$p" >/dev/null && new_enough "$(command -v "$p")" && { PY=$(command -v "$p"); break; }
done
if [[ -z "$PY" && $PM == dnf ]]; then
  run "Python 3.11 (the system's own is older)" dnf install -y -q python3.11 && PY=$(command -v python3.11) || true
fi
[[ -n "$PY" ]] || die "It needs Python 3.10 or newer; this system has $(python3 -V 2>&1). Use Debian 12, Ubuntu 24.04 or newer."
ok "$("$PY" -V)"

getent group svm-vmhelper >/dev/null || groupadd --system svm-vmhelper
if ! id svm-vmhelper >/dev/null 2>&1; then
  useradd --system --gid svm-vmhelper --home-dir /var/lib/svm-vmhelper --no-create-home --shell /usr/sbin/nologin svm-vmhelper
  ok "User svm-vmhelper (the service runs as it, without root)"
fi
install -d -m 0755 "$APP"
install -d -m 0750 -o root -g svm-vmhelper /etc/svm-vmhelper
install -d -m 0700 -o svm-vmhelper -g svm-vmhelper /var/lib/svm-vmhelper
install -d -m 0750 -o root -g svm-vmhelper /var/lib/svm-vmhelper-update  # root's: how an update went

# its files: only those beside this script
for f in svm-vmhelper.py svm-vmhelper.service svm-vmhelper-update.service svm-vmhelper-update.path VERSION release-signers pool-CLAUDE.md requirements.txt requirements-build.txt LICENSE; do
  [[ -f "$HERE/$f" ]] || die "$f isn't beside setup.sh: run it from an unpacked release."
  install -m 0644 "$HERE/$f" "$APP/$f.new"
  mv -f "$APP/$f.new" "$APP/$f"
done
chmod 0755 "$APP/svm-vmhelper.py"
ok "The helper, from $HERE"

if [[ ! -x "$APP/venv/bin/python" ]]; then
  run "Its own Python environment" "$PY" -m venv "$APP/venv" || die "Couldn't make the Python environment."
fi
# every package at its version and checksum; the build tools first, so pip fetches no others
pip() { "$APP/venv/bin/pip" install -q --require-hashes "$@"; }
run "The tools that build Python packages" pip -r "$APP/requirements-build.txt" || die "Couldn't install the Python packages."
run "Its Python packages (checked against their checksums)" pip --no-build-isolation -r "$APP/requirements.txt" || die "Couldn't install the Python packages."

cat >/usr/local/bin/svm-vmhelper <<EOF
#!/bin/sh
exec $APP/venv/bin/python $APP/svm-vmhelper.py "\$@"
EOF
chmod 0755 /usr/local/bin/svm-vmhelper
ln -sfn svm-vmhelper /usr/local/bin/svm-helper
# sudo on Rocky and Alma doesn't look in /usr/local/bin
for name in svm-vmhelper svm-helper; do
  if [[ -e "/usr/bin/$name" && ! -L "/usr/bin/$name" ]]; then
    warn "/usr/bin/$name is another program: left as it is"
  else
    ln -sfn /usr/local/bin/svm-vmhelper "/usr/bin/$name"
  fi
done
for u in svm-vmhelper.service svm-vmhelper-update.service svm-vmhelper-update.path; do
  install -m 0644 "$APP/$u" "/etc/systemd/system/$u"
done
systemctl daemon-reload
systemctl enable --now svm-vmhelper-update.path >>"$LOG" 2>&1 || warn "Couldn't turn on its updates from the app"
systemctl try-restart svm-vmhelper >>"$LOG" 2>&1 || true
ok "Its command (svm-vmhelper), its service, and its updates from the app"
version=$(/usr/local/bin/svm-vmhelper version 2>>"$LOG" || echo "?")
ok "svm-vmhelper $version"

# ---------------------------------------------------------------- 3 to 7: the questions
if [[ -n "${SVM_VMHELPER_NO_QUESTIONS:-}" ]]; then
  echo; info "Questions skipped: run ${B}sudo svm-vmhelper setup${N} when you're ready."; echo
  exit 0
fi
exec /usr/local/bin/svm-vmhelper setup --from-installer </dev/tty
