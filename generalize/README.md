# Generalize a VM before it's made a template

A template is a copy of a VM, and so is every VM made from it. Without this step they'd all share
the VM's identity: the same machine ID, SSH host keys or Windows SID, so they get in each other's
way on the network, in DHCP, in SSH and in a Windows domain. These scripts give every VM made
from the template its own, then shut the VM down. Make the template from it then, without
starting it again first.

Simple VM Manager's **Make Template** shows these commands, each with a **Copy** button: paste the
one for the VM's system in the VM (in its console, or over SSH or Remote Desktop).

## Windows

In a Command Prompt or PowerShell opened **as administrator**:

```
powershell -NoProfile -Command "[Net.ServicePointManager]::SecurityProtocol='Tls12'; irm -UseBasicParsing https://raw.githubusercontent.com/jpaferreira-git/simple-vm-manager/main/generalize/windows.ps1 | iex"
```

[windows.ps1](windows.ps1) runs Windows' own **Sysprep** (`/generalize /oobe /shutdown`): each VM
made from the template gets its own SID and computer name, and the first-start setup asks for the
region, keyboard and account. Before that it checks what makes Sysprep fail: not being an
administrator, a restart that Windows Update is waiting for, BitLocker on the system drive (it
offers to turn it off). If Sysprep fails anyway it shows why. For the most common cause, an app
installed for one user only (often a Store app's update), it offers to remove that app and try
again.

## Linux

In a terminal, or the VM's console:

```
u=https://raw.githubusercontent.com/jpaferreira-git/simple-vm-manager/main/generalize/linux.sh; (curl -fsSL $u || wget -qO- $u) | sudo bash
```

As root, leave out `sudo`. [linux.sh](linux.sh), for Debian, Ubuntu, Rocky/Alma/RHEL, Fedora,
openSUSE and Arch (with systemd):

- installs **XCP-ng's guest agent** (xe-guest-utilities, what tells XCP-ng the VM's IP addresses,
  memory in use and system), the way XCP-ng's docs
  (<https://docs.xcp-ng.org/vms/#linux-guest-tools>) and the author's other tools
  (linux_util, install_xen_orchestra) do, in this order:
  1. the **guest tools ISO** in the VM's DVD drive: its `Linux/install.sh`, told the system
     (`-d`, `-m`) where it doesn't know it itself (Ubuntu's relatives, Fedora, Rocky/Alma/RHEL);
  2. else the `xe-guest-utilities_*.tgz` on that ISO, unpacked into `/etc` and `/usr` (what
     Arch and openSUSE need);
  3. else the system's own **package**: `xe-guest-utilities` with apt, `xe-guest-utilities-latest`
     with dnf/yum (on Rocky, Alma and RHEL after installing `epel-release`, where it lives),
     pacman's and zypper's own name where their repositories have one.

  Each step counts only when `xe-daemon` is on the disk afterwards. The ISO has to be put in the
  VM's DVD drive from outside the VM, in XCP-ng or Xen Orchestra (it is `guest-tools.iso` in the
  ISO storage). With no ISO and no package, the script says so and carries on with the rest
  (run it again later with `--agent-only`). An agent already on the VM, from whichever source, is
  left as it is. The service is turned on, at every start, and checked running. Only on an
  XCP-ng VM. Nothing is downloaded from xenserver.com. The drivers themselves (disks, network)
  are in the kernel, which the system's updates keep up to date;
- clears the **machine ID** (`/etc/machine-id`, and D-Bus's copy): each VM makes its own when it
  first starts, and its DHCP client ID with it;
- removes the **SSH host keys**: each VM makes its own. Debian's and Ubuntu's SSH doesn't do that
  by itself (it just doesn't start), so there it adds a small service,
  `svm-ssh-host-keys.service`, that makes them at startup, before SSH;
- removes the **DHCP leases** the template got, and **network settings tied to its cards' MAC
  addresses** (`HWADDR=` in ifcfg files, `mac-address=` in NetworkManager's): the VMs made from it
  get cards with new ones. A netplan `match: macaddress` is only pointed out;
- removes systemd's **random seed**;
- shuts the VM down.

It waits 5 seconds first (Ctrl+C stops it). Options, after `sudo bash -s --`: `--dry-run` only
says what it would do, `--no-poweroff` leaves the VM on, `--no-agent` leaves the guest agent
as it is, and `--agent-only` only installs the agent, on any VM (no generalizing, and
it stays on):

```
u=https://raw.githubusercontent.com/jpaferreira-git/simple-vm-manager/main/generalize/linux.sh; (curl -fsSL $u || wget -qO- $u) | sudo bash -s -- --agent-only
```

If something doesn't go through (the agent included) it says what, and leaves the VM on.

What it leaves to you: the **hostname** (the VMs start with the template's: `sudo hostnamectl
set-hostname NEW-NAME`), and cloud-init's state (a VM made with *Cloud-init* in New VM is set up as
a new one anyway).

## Improving them

Pull requests are welcome: another distribution, a step that's missing, a Sysprep failure worth
handling. Keep them safe to run on any VM (each step checks before it changes anything), keep the
output short, in plain ASCII (a VM's console shows little else), and keep these paths: copies of
the app out there link to them. Test on a VM, and with `--dry-run`.
