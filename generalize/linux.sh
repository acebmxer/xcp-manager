#!/usr/bin/env bash
# Generalizes a Linux VM before it's made a template, so the VMs made from it don't clash: each
# one gets its own machine ID (and with it its own DHCP client ID), its own SSH host keys, and no
# leftovers tied to the template's network cards. First it installs XCP-ng's guest agent from the
# guest tools ISO or the system's own package, so they all have it. Then it shuts
# the VM down.
#
# Simple VM Manager's Make Template shows the command that runs it, to paste in the VM's terminal
# (or its console):
#
#   u=https://raw.githubusercontent.com/jpaferreira-git/simple-vm-manager/main/generalize/linux.sh; (curl -fsSL $u || wget -qO- $u) | sudo bash
#
# Options, after "sudo bash -s --":  --dry-run  only says what it would do
#                                    --no-poweroff  leaves the VM on at the end
#                                    --no-agent  leaves the guest agent as it is
#                                    --agent-only  only installs XCP-ng's agent:
#                                                  no generalizing, and the VM stays on
# For Debian, Ubuntu, Rocky/Alma/RHEL, Fedora, openSUSE and Arch (with systemd). Run it as root.
#
# Free software under the MIT license, given as it is, with no warranty: read it before you run it.
# Improvements are welcome, as a pull request (see README.md here). Copies of the app out there
# link to this path: keep it.

# Everything is in functions and runs from the last line, so a download cut short runs nothing.

DRY=
POWEROFF=1
AGENT=1
ONLY_AGENT=
FAILED=
AGENT_FAILED=
UNIT=svm-ssh-host-keys.service
DOCS="https://github.com/jpaferreira-git/simple-vm-manager/tree/main/generalize"

# ASCII only: the Linux console's fonts (what a VM's console shows) lack most symbols
done_() { printf '  + %s\n' "$*"; }
none() { printf '  . %s\n' "$*"; }
fail() {
    printf '  x %s\n' "$*"
    FAILED=1
}
warn() { printf '  ! %s\n' "$*"; }
would() { printf '      would run: %s\n' "$*"; }

# Runs a command; with --dry-run only shows it
run() {
    if [[ -n $DRY ]]; then
        would "$*"
        return 0
    fi
    "$@"
}

# 0. XCP-ng's guest agent (xe-guest-utilities): what tells XCP-ng a VM's IP addresses, its memory in
#    use and its system. (Its drivers, for disks and network, are in the kernel, which the system's
#    own updates keep up to date.) Installed as xcp-manager's author's other tools do it,
#    linux_util's lib/installers/xen_guest_utilities.sh and install_xen_orchestra's
#    tpl_prep_fedora, in the same order and by the same commands (XCP-ng's docs,
#    https://docs.xcp-ng.org/vms/#linux-guest-tools):
#      1. the guest tools ISO in the VM's DVD drive: its Linux/install.sh, told the system with
#         -d and -m where it doesn't know it by itself;
#      2. else the xe-guest-utilities_*.tgz on that ISO, unpacked into /etc and /usr;
#      3. else the system's own package (epel-release first on Rocky/Alma/RHEL).
#    Each step is checked by xe-daemon being on the disk, not by its exit status. An agent already
#    here, whichever way it got here, is left as it is. This differs from those two where it has to:
#    it runs as root and asks nothing (it's piped into bash, so it has no keyboard), it mounts the
#    ISO on a folder of its own instead of /mnt, and it carries on without the agent when no step
#    works, so the rest of the generalizing is done.

# Whether this is a VM on XCP-ng (or Xen): any of the signs, as a VM's kernel may show only
# some of them (/proc/xen only once xenfs is loaded, /sys/hypervisor only where it's built in)
is_xen() {
    [[ -d /proc/xen || -d /sys/bus/xen/devices || $(cat /sys/hypervisor/type 2>/dev/null) == xen ]] && return 0
    [[ $(systemd-detect-virt --vm 2>/dev/null) == xen ]] && return 0
    grep -qsi '^xen' /sys/class/dmi/id/sys_vendor
}

# The agent's version installed here, if any (the packages linux_util knows: xe-guest-utilities, or
# on Fedora and EPEL xe-guest-utilities-latest, or the Rust xen-guest-agent)
agent_installed() {
    local p
    for p in xe-guest-utilities xen-guest-agent xe-guest-utilities-latest; do
        if command -v dpkg-query >/dev/null; then
            dpkg-query -W -f='${Status} ${Version}\n' "$p" 2>/dev/null | awk '$3 == "installed" { print $4 }' | grep . && return
        elif command -v rpm >/dev/null; then
            rpm -q --quiet "$p" && rpm -q --qf '%{VERSION}-%{RELEASE}\n' "$p" | sort -V | tail -n 1 && return
        elif command -v pacman >/dev/null; then
            pacman -Q "$p" 2>/dev/null | awk '{ print $2 }' | grep . && return
        fi
    done
}

# Whether the agent is on the disk (the ISO and the packages all bring xe-daemon), as install_xen_orchestra
# checks it
guest_tools_present() {
    command -v xe-daemon >/dev/null 2>&1 || [[ -x /usr/sbin/xe-daemon || -x /usr/bin/xe-daemon ]]
}

# The service that runs it: the ISO's and the Fedora/EPEL packages' xe-linux-distribution, Ubuntu's
# xe-daemon, the Rust one's xen-guest-agent
guest_service() {
    local s
    for s in xe-linux-distribution xe-daemon xen-guest-agent; do
        systemctl cat "$s.service" >/dev/null 2>&1 && {
            echo "$s"; return
        }
    done
}

# The service on, and on at every start (the packages of Fedora and EPEL leave it off); and checked
# running, as linux_util's _verify_xen_services does (a minute's patience at most)
agent_running() {
    [[ -d /run/systemd/system ]] || return 0
    local svc
    systemctl daemon-reload 2>/dev/null
    svc=$(guest_service)
    if [[ -z $svc ]]; then
        warn "The guest agent has no systemd service here: it may need starting by hand"
        return 0
    fi
    systemctl enable "$svc.service" >/dev/null 2>&1
    systemctl start "$svc.service" >/dev/null 2>&1
    for _ in 1 2 3 4 5 6; do
        systemctl is-active --quiet "$svc.service" && return 0
        sleep 5
    done
    warn "The guest agent's service ($svc) isn't running: see systemctl status $svc"
}

# A step of the agent's that failed: the VM stays on, so it's seen
agent_fail() {
    fail "$*"
    AGENT_FAILED=1
}

# The system's family, as linux_util's detect_distro names it: debian, fedora, rhel, arch, suse
# (GDISTRO is its id in /etc/os-release, GMAJOR its major version)
guest_family() {
    local ID='' ID_LIKE='' VERSION_ID=''
    # shellcheck source=/dev/null
    [[ -f /etc/os-release ]] && . /etc/os-release
    GDISTRO=$ID
    GMAJOR=${VERSION_ID%%.*}
    case $ID in
        ubuntu | kubuntu | debian | linuxmint | pop | elementary | zorin | kali | neon) GFAMILY=debian ;;
        fedora) GFAMILY=fedora ;;
        rhel | centos | rocky | alma | ol | almalinux) GFAMILY=rhel ;;
        arch | manjaro | endeavouros | garuda | artix | cachyos) GFAMILY=arch ;;
        opensuse-leap | opensuse-tumbleweed | sles | opensuse-microos | opensuse) GFAMILY=suse ;;
        *)
            case $ID_LIKE in
                *debian* | *ubuntu*) GFAMILY=debian ;;
                *fedora* | *rhel*) GFAMILY=fedora ;;
                *arch*) GFAMILY=arch ;;
                *suse*) GFAMILY=suse ;;
                *) GFAMILY= ;;
            esac
            ;;
    esac
}

# 1 and 2: from the guest tools ISO in the DVD drive, if there is one. Mounted on a folder of its
# own, and unmounted at the end. Returns 1 when there's no disc to mount, 2 when there is one that
# installed nothing.
agent_from_iso() {
    local mnt flags='' tgz
    mnt=$(mktemp -d) || return 1
    if ! mount -o ro /dev/cdrom "$mnt" 2>/dev/null; then
        rmdir "$mnt"
        return 1
    fi
    # install.sh knows Debian, CentOS, RHEL, SLES and Ubuntu by name: the others are told (-d, -m)
    case $GFAMILY in
        debian) [[ $GDISTRO == ubuntu || $GDISTRO == debian ]] || flags="-d ubuntu -m $GMAJOR" ;;
        rhel) flags="-d rhel -m $GMAJOR" ;;
        fedora) flags="-d fedora -m $GMAJOR" ;;
    esac
    if [[ -f $mnt/Linux/install.sh ]]; then
        # shellcheck disable=SC2086
        bash "$mnt/Linux/install.sh" -n $flags </dev/null >/dev/null 2>&1
        if guest_tools_present; then
            umount "$mnt" 2>/dev/null
            rmdir "$mnt" 2>/dev/null
            return 0
        fi
    fi
    # (the ISO's own archive: "_all.tgz" in the docs, named for the processor on the 8.3 ISO)
    tgz=$(find "$mnt/Linux/" \( -name 'xe-guest-utilities_*_all.tgz' -o -name "xe-guest-utilities_*_$(uname -m).tgz" \) 2>/dev/null | head -n 1)
    if [[ -n $tgz ]]; then
        # (into / with tar, which follows /usr/sbin where it's a link to /usr/bin, as it is on
        # Fedora and Arch: their cp -a stops there)
        tar -xzf "$tgz" -C / --keep-directory-symlink --no-same-owner 2>/dev/null
        if guest_tools_present; then
            umount "$mnt" 2>/dev/null
            rmdir "$mnt" 2>/dev/null
            return 0
        fi
    fi
    umount "$mnt" 2>/dev/null
    rmdir "$mnt" 2>/dev/null
    return 2
}

# 3: the system's own package, as linux_util's _install_from_repository (epel-release first on
# the RHEL family, as it does)
agent_from_package() {
    export DEBIAN_FRONTEND=noninteractive
    case $GFAMILY in
        debian)
            apt-get update -q >/dev/null 2>&1
            apt-get install -y xe-guest-utilities >/dev/null 2>&1
            ;;
        rhel)
            yum install -y epel-release >/dev/null 2>&1
            yum install -y xe-guest-utilities-latest >/dev/null 2>&1 || yum install -y xe-guest-utilities >/dev/null 2>&1
            ;;
        fedora) dnf install -y xe-guest-utilities-latest >/dev/null 2>&1 || dnf install -y xe-guest-utilities >/dev/null 2>&1 ;;
        arch) pacman -S --noconfirm xe-guest-utilities >/dev/null 2>&1 ;;
        suse) zypper --non-interactive install xe-guest-utilities >/dev/null 2>&1 ;;
    esac
    guest_tools_present
}

agent() {
    [[ -n $AGENT ]] || return 0
    if ! is_xen; then
        none "Not an XCP-ng VM: its agent left out"
        return
    fi
    local have
    have=$(agent_installed)
    if [[ -n $have ]] || guest_tools_present; then
        done_ "The guest agent is installed${have:+ ($have)}: left as it is"
        [[ -n $DRY ]] || agent_running
        return
    fi
    if [[ -n $DRY ]]; then
        would "install XCP-ng's guest agent: from the guest tools ISO in the DVD drive, else from the system's package"
        return
    fi
    guest_family
    local iso=0
    agent_from_iso || iso=$?
    if ((iso == 0)); then
        done_ "XCP-ng's guest agent installed from the guest tools ISO"
    elif agent_from_package; then
        done_ "XCP-ng's guest agent installed from the system's package"
    else
        if ((iso == 2)); then
            warn "XCP-ng's guest agent isn't installed: the disc in the DVD drive didn't install it, and this system has no package for it."
        else
            warn "XCP-ng's guest agent isn't installed: no guest tools ISO in the DVD drive, and this system has no package for it."
        fi
        warn "Insert guest-tools.iso in the VM's DVD drive (from outside it, in XCP-ng or Xen Orchestra), then run this again with: sudo bash -s -- --agent-only"
        return
    fi
    agent_running
}

# 1. Machine ID. Left empty, systemd makes a new one when the VM first starts. DHCP client IDs,
#    journald and much else come from it, so two VMs with the same one get in each other's way.
machine_id() {
    if [[ -f /etc/machine-id ]]; then
        if run truncate -s 0 /etc/machine-id; then
            done_ "Machine ID cleared: each VM makes its own when it first starts"
        else
            fail "Couldn't clear /etc/machine-id"
        fi
    else
        none "No machine ID to clear"
    fi
    # D-Bus's own copy, where it isn't just a link to /etc/machine-id
    if [[ -f /var/lib/dbus/machine-id && ! -L /var/lib/dbus/machine-id ]]; then
        if run rm -f /var/lib/dbus/machine-id; then
            done_ "D-Bus's copy of the machine ID removed"
        else
            fail "Couldn't remove /var/lib/dbus/machine-id"
        fi
    fi
}

# Whether SSH makes the host keys it's missing when it starts: Rocky/RHEL/Fedora (sshd-keygen),
# openSUSE (sshd-gen-keys-start) and Arch (sshdgenkeys) do; Debian and Ubuntu don't.
ssh_makes_own_keys() {
    local d f
    for d in /etc/systemd/system /usr/lib/systemd/system /lib/systemd/system; do
        for f in sshd-keygen@.service sshd-keygen.service sshdgenkeys.service; do
            [[ -e $d/$f ]] && return 0
        done
        for f in ssh.service sshd.service; do
            grep -qs -e keygen -e gen-keys "$d/$f" && return 0
        done
    done
    return 1
}

# The service that makes the SSH host keys at startup, for systems whose SSH doesn't ($1: ssh-keygen)
unit_text() {
    cat <<EOF
# From Simple VM Manager's generalize script ($DOCS):
# this system's SSH doesn't make its host keys when they're missing, so this does, at startup.
[Unit]
Description=Make this machine's own SSH host keys
Documentation=$DOCS
ConditionPathExistsGlob=!/etc/ssh/ssh_host_*_key
Before=ssh.service sshd.service

[Service]
Type=oneshot
ExecStart=$1 -A

[Install]
WantedBy=multi-user.target
EOF
}

# 2. SSH host keys: the VM's identity to SSH clients. Removed here; each VM makes its own.
ssh_keys() {
    local keys=(/etc/ssh/ssh_host_*)
    if [[ ! -e ${keys[0]} ]]; then
        none "No SSH host keys"
        return
    fi
    if run rm -f "${keys[@]}"; then
        done_ "SSH host keys removed: each VM makes its own"
    else
        fail "Couldn't remove the SSH host keys (/etc/ssh/ssh_host_*)"
        return
    fi
    ssh_makes_own_keys && return
    # Debian and Ubuntu: without keys SSH wouldn't start, so a small service makes them when the
    # VM starts, before SSH (and does nothing once they're there)
    local keygen
    keygen=$(command -v ssh-keygen) || keygen=/usr/bin/ssh-keygen
    if [[ ! -d /etc/systemd/system ]]; then
        fail "No systemd here: on each VM made from it, run: sudo ssh-keygen -A"
        return
    fi
    if [[ -n $DRY ]]; then
        would "write /etc/systemd/system/$UNIT (runs $keygen -A at startup, before SSH)"
        would "ln -sf ../$UNIT /etc/systemd/system/multi-user.target.wants/$UNIT"
        return
    fi
    if unit_text "$keygen" >"/etc/systemd/system/$UNIT" \
        && mkdir -p /etc/systemd/system/multi-user.target.wants \
        && ln -sf "../$UNIT" "/etc/systemd/system/multi-user.target.wants/$UNIT"; then
        done_ "Each VM makes its SSH host keys when it starts ($UNIT)"
    else
        fail "Couldn't add $UNIT: on each VM made from it, run: sudo ssh-keygen -A"
    fi
}

# 3. Network: the addresses the template got from DHCP, and settings tied to its cards' MAC
#    addresses (the VMs made from it get cards with new ones)
network() {
    local f changed=
    shopt -s nullglob
    # (client leases only: /var/lib/dhcp/dhcpd.leases is a DHCP server's, if this VM is one)
    local leases=(/var/lib/dhcp/dhclient* /var/lib/dhclient/*.lease*
        /var/lib/NetworkManager/*.lease /var/lib/NetworkManager/dhclient-*
        /var/lib/wicked/lease-*)
    if ((${#leases[@]})); then
        if run rm -f "${leases[@]}"; then
            done_ "DHCP leases removed (${#leases[@]})"
        else
            fail "Couldn't remove the DHCP leases"
        fi
    fi
    # old systems' names for cards, by MAC address
    if [[ -f /etc/udev/rules.d/70-persistent-net.rules ]]; then
        run rm -f /etc/udev/rules.d/70-persistent-net.rules && changed=1
    fi
    # RHEL/CentOS ifcfg files (and openSUSE's) with HWADDR=
    for f in /etc/sysconfig/network-scripts/ifcfg-* /etc/sysconfig/network/ifcfg-*; do
        grep -qs '^HWADDR=' "$f" && run sed -i '/^HWADDR=/d' "$f" && changed=1
    done
    # NetworkManager connections tied to a MAC address
    for f in /etc/NetworkManager/system-connections/*; do
        grep -qs '^mac-address=' "$f" && run sed -i '/^mac-address=/d' "$f" && changed=1
    done
    shopt -u nullglob
    if [[ -n $changed ]]; then
        done_ "Network settings no longer tied to the template's MAC addresses"
    fi
    # netplan's "match: macaddress" (cloud images) is YAML, left as it is: said instead. Where
    # cloud-init wrote it, cloud-init writes it again for a VM it sets up as a new one.
    if grep -qs -i 'macaddress' /etc/netplan/*.yaml; then
        warn "/etc/netplan matches a MAC address: unless cloud-init sets up each VM, take that match out"
    fi
}

# 4. The random seed systemd keeps between starts: the same in every copy otherwise
random_seed() {
    if [[ -f /var/lib/systemd/random-seed ]]; then
        if run rm -f /var/lib/systemd/random-seed; then
            done_ "Random seed removed"
        else
            fail "Couldn't remove /var/lib/systemd/random-seed"
        fi
    fi
}

main() {
    local a
    for a in "$@"; do
        case $a in
            --dry-run) DRY=1 ;;
            --no-poweroff) POWEROFF= ;;
            --no-agent) AGENT= ;;
            --agent-only) ONLY_AGENT=1 ;;
            *)
                printf 'Unknown option: %s (there are --dry-run, --no-poweroff, --no-agent and --agent-only)\n' "$a"; return 2
                ;;
        esac
    done
    if [[ -z $DRY && $EUID -ne 0 ]]; then
        echo "Run it as root: with sudo, or as root without it."
        return 1
    fi

    if [[ -n $ONLY_AGENT ]]; then
        echo "XCP-ng's guest agent for this VM (Simple VM Manager)"
        [[ -n $DRY ]] && echo "Dry run: nothing is changed."
        AGENT=1
        agent
        if [[ -n $FAILED ]]; then
            echo
            echo "The guest agent is left as it was (see above)."
            return 1
        fi
        return 0
    fi

    echo "Generalizing this VM for a template (Simple VM Manager)"
    if [[ -n $DRY ]]; then
        echo "Dry run: nothing is changed."
    else
        echo "Starting in 5 seconds: Ctrl+C stops it."
        sleep 5
    fi

    agent
    machine_id
    ssh_keys
    network
    random_seed

    if [[ -n $FAILED ]]; then
        echo
        echo "Not everything went through (marked x above): it stays on. See to those, then run it again."
        if [[ -n $AGENT_FAILED ]]; then
            echo "To leave the guest agent as it is, run the same command with \"-s -- --no-agent\" after \"sudo bash\"."
        fi
        return 1
    fi
    echo
    echo "Done. Each VM made from it is named $(uname -n) at first: give it its own name with"
    echo "  sudo hostnamectl set-hostname NEW-NAME"
    if [[ -n $DRY ]]; then
        echo "(It would shut down now.)"
    elif [[ -n $POWEROFF ]]; then
        echo "Shutting down now. Then make the template in Simple VM Manager."
        sync
        poweroff
    else
        echo "Shut it down, then make the template in Simple VM Manager (don't start it again first)."
    fi
}

main "$@"
