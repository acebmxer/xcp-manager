#!/usr/bin/env bash
# Generalizes a Linux VM before it's made a template, so the VMs made from it don't clash: each
# one gets its own machine ID (and with it its own DHCP client ID), its own SSH host keys, and no
# leftovers tied to the template's network cards. First it installs XCP-ng's guest agent from the
# system's own package repositories, where it has the package, so they all have it. Then it shuts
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
#    own updates keep up to date.) It comes from the system's own package repositories, where it
#    has the package (XCP-ng's docs, docs.xcp-ng.org/vms): Ubuntu's, as xe-guest-utilities;
#    Fedora's, and EPEL's on Rocky/Alma/RHEL, as xe-guest-utilities-latest. Nothing is downloaded
#    from anywhere else, and an agent already here, whichever way it got here, is left as it is.

# Whether this is a VM on XCP-ng (or Xen): any of the signs, as a VM's kernel may show only
# some of them (/proc/xen only once xenfs is loaded, /sys/hypervisor only where it's built in)
is_xen() {
    [[ -d /proc/xen || -d /sys/bus/xen/devices || $(cat /sys/hypervisor/type 2>/dev/null) == xen ]] && return 0
    [[ $(systemd-detect-virt --vm 2>/dev/null) == xen ]] && return 0
    grep -qsi '^xen' /sys/class/dmi/id/sys_vendor
}

# The agent's version installed here, if any (the package is xe-guest-utilities, or on Fedora and
# EPEL xe-guest-utilities-latest)
agent_installed() {
    if command -v dpkg-query >/dev/null; then
        dpkg-query -W -f='${Status} ${Version}\n' xe-guest-utilities 2>/dev/null | awk '$3 == "installed" { print $4 }'
    elif command -v rpm >/dev/null; then
        local p
        for p in xe-guest-utilities xe-guest-utilities-latest; do
            rpm -q --quiet "$p" && rpm -q --qf '%{VERSION}-%{RELEASE}\n' "$p" | sort -V | tail -n 1 && return
        done
    fi
}

# The agent's service on, and on at every start: Fedora's and EPEL's packages leave it off, and
# Ubuntu's names it xe-daemon
agent_running() {
    [[ -d /run/systemd/system ]] || return 0
    local unit
    for unit in xe-linux-distribution xe-daemon; do
        systemctl cat "$unit.service" >/dev/null 2>&1 || continue
        systemctl enable --now "$unit.service" >/dev/null 2>&1 \
            || warn "XCP-ng's agent didn't start: see systemctl status $unit"
        return
    done
}

# A step of the agent's that failed: the VM stays on, so it's seen
agent_fail() {
    fail "$*"
    AGENT_FAILED=1
}

# The package manager's own name for the agent, if the system's repositories have it (the lists
# refreshed first where they'd be empty, as on a fresh Debian or Ubuntu): "apt xe-guest-utilities",
# "dnf xe-guest-utilities-latest"... Nothing when they don't.
agent_package() {
    if command -v apt-get >/dev/null && command -v apt-cache >/dev/null; then
        [[ -n $DRY ]] || apt-get update -qq >/dev/null 2>&1
        apt-cache policy xe-guest-utilities 2>/dev/null | awk '/Candidate:/ && $2 != "(none)" { found = 1 } END { exit !found }' \
            && echo "apt xe-guest-utilities"
    elif command -v dnf >/dev/null || command -v yum >/dev/null; then
        local m=dnf
        command -v dnf >/dev/null || m=yum
        "$m" -q list available xe-guest-utilities-latest >/dev/null 2>&1 && echo "$m xe-guest-utilities-latest"
    elif command -v zypper >/dev/null; then
        zypper -q search -x xe-guest-utilities >/dev/null 2>&1 && echo "zypper xe-guest-utilities"
    fi
}

agent() {
    [[ -n $AGENT ]] || return 0
    if ! is_xen; then
        none "Not an XCP-ng VM: its agent left out"
        return
    fi
    local have found manager pkg log
    have=$(agent_installed)
    if [[ -n $have ]]; then
        done_ "The guest agent is installed ($have): left as it is"
        [[ -n $DRY ]] || agent_running
        return
    fi
    found=$(agent_package)
    if [[ -z $found ]]; then
        warn "This system's repositories have no XCP-ng guest agent: left out (see https://docs.xcp-ng.org/vms/)"
        return
    fi
    read -r manager pkg <<<"$found"
    if [[ -n $DRY ]]; then
        would "$manager install -y $pkg"
        return
    fi
    log=$(mktemp) || {
        agent_fail "Couldn't make a temporary file for XCP-ng's guest agent: left as it was"; return
    }
    if DEBIAN_FRONTEND=noninteractive "$manager" install -y "$pkg" >"$log" 2>&1; then
        agent_running
        done_ "XCP-ng's guest agent installed ($(agent_installed))"
    else
        tail -n 5 "$log" | sed 's/^/      /'
        agent_fail "Couldn't install XCP-ng's guest agent ($pkg): left as it was"
    fi
    rm -f "$log"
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
