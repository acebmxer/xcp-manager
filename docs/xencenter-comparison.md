# xcp-manager and XenCenter

What xcp-manager does next to XenCenter, a Windows console for XenServer that also works with
XCP-ng, as of xcp-manager **0.2.0** (January 2027). xcp-manager works with XCP-ng pools
only (tested on 8.3) and covers what a small or home pool uses most; the big-pool features (high
availability, Workload Balancing, Active Directory…) are left to XenCenter. The xcp-manager column
was checked against the code; the XenCenter column is kept from the XenCenter 2026.6.0 manual, as
the original app's page had it, and wasn't read again. A tick means the feature is in the app, not
that it has been tried on a real pool: [note 4](#notes) lists what hasn't.

✅ it does · ❌ it doesn't · ¹ ² ³ ⁴ ⁵ ⁶ see the [notes](#notes) at the end

Spotted a mistake? [Open an issue](https://github.com/acebmxer/xcp-manager/issues).

## Where it runs

| | xcp-manager | XenCenter |
|---|:---:|:---:|
| Linux | ✅ | ❌ |
| Windows | ✅¹ | ✅ |
| macOS | ✅¹ | ❌ |
| Light and dark themes | ✅ | ❌ |
| A demo server, to try it without a real one | ✅ | ❌ |
| Passwords kept safe | ✅ | ✅ |

## Pools

| | xcp-manager | XenCenter |
|---|:---:|:---:|
| Connect to a pool (its other servers lead to the master) | ✅ | ✅ |
| Overview: servers, VMs, load, capacity | ✅ | ✅ |
| Install updates: one server, or the whole pool one server at a time, its VMs moved off first and its high availability turned off and back on | ✅ | ✅ |
| Schedule them for a day and time | ✅ | ❌ |
| Change every server's root password | ✅ | ✅ |
| Server status report, for support | ✅ | ✅ |
| Create a pool; add or remove a server | ❌ | ✅ |
| Make another server the master | ❌ | ✅ |
| High availability | ❌ | ✅ |
| Workload Balancing | ❌ | ✅ |
| Disaster recovery | ❌ | ✅ |
| Rolling pool upgrade, to a new major version | ✅⁴ | ✅ |
| Active Directory and roles | ❌ | ✅ |

## Servers

| | xcp-manager | XenCenter |
|---|:---:|:---:|
| Restart, shut down | ✅ | ✅ |
| Power on (Wake-on-LAN) | ✅ | ✅ |
| Maintenance mode | ✅ | ✅ |
| Restart the toolstack | ✅ | ✅ |
| Back up and restore | ✅ | ✅ |
| Its text console | ✅ | ✅ |
| Turn SSH access on or off | ✅⁵ | ✅ |
| IP address, DNS and hostname | ✅ | ✅ |
| Renew its certificate | ✅ | ✅ |
| Its USB devices, and the VM each is passed to | ✅ | ✅ |
| Install your own certificate | ❌ | ✅ |
| Send its logs to a syslog server | ❌ | ✅ |
| Multipathing | ❌ | ✅ |
| GPUs | ❌ | ✅ |
| The control domain's memory | ❌ | ✅ |
| Supplemental packs and driver disks | ❌ | ✅ |

## Virtual machines

| | xcp-manager | XenCenter |
|---|:---:|:---:|
| New VM from an ISO | ✅ | ✅ |
| New VM from a template | ✅ | ✅ |
| New VM from a snapshot | ✅ | ✅ |
| New VM set up by cloud-init | ✅ | ❌ |
| Start, shut down, reboot, suspend, resume, force | ✅ | ✅ |
| Its console, with Ctrl+Alt+Del | ✅ | ✅ |
| Clipboard shared with Windows VMs (with VM Tools) | ✅ | ✅ |
| Type the clipboard into any console (Linux, installers, login screens) | ✅ | ❌ |
| Console in a window of its own | ❌ | ✅ |
| Remote Desktop to Windows VMs | ❌ | ✅ |
| CPUs, memory, boot order, start with its server | ✅ | ✅ |
| Memory as a range (dynamic memory): shown, and set to one size | ❌ | ✅ |
| Disks: add, grow, remove; the DVD drive | ✅ | ✅ |
| Attach a disk that already exists | ❌ | ✅ |
| Give a VM a server's whole internal disk, as a NAS wants (its links on the server made too) | ✅ | ❌ |
| Network cards: add, remove, another network | ✅ | ✅ |
| USB pass-through | ✅ | ✅ |
| Virtual TPM and Secure Boot | ✅ | ✅ |
| GPU and vGPU | ❌ | ✅ |
| Install the VM Tools | ❌⁶ | ✅ |
| Make it ready to become a template (a script run in the VM that gives each copy its own identity) | ✅ | ❌ |
| Copy | ✅ | ✅ |
| Move to another server or storage, live | ✅ | ✅ |
| Migrate to Server in its menu (one click), and several VMs at once | ✅ | ✅ |
| Move to another pool | ❌ | ✅ |
| Make a template | ✅ | ✅ |
| Delete, with its disks | ✅ | ✅ |
| Started in order, with a wait between them, when the pool starts (XenCenter: only in a vApp, or after a high-availability failure) | ✅² | ❌ |
| vApps (VMs started together, in order, by hand) | ❌ | ✅ |
| VM groups (VMs kept on different servers) | ❌ | ✅ |

## Organizing

| | xcp-manager | XenCenter |
|---|:---:|:---:|
| A tree of pools, servers, VMs and storage, with a search | ✅ | ✅ |
| Tags, folders and custom fields | ❌ | ✅ |
| Saved searches | ❌ | ✅ |

## Snapshots

| | xcp-manager | XenCenter |
|---|:---:|:---:|
| Take one (with its memory too), revert, delete | ✅ | ✅ |
| A template or a file from a snapshot | ✅ | ✅ |
| Snapshot schedules | ✅ | ✅ |
| A schedule's missed time made up | ✅² | ❌ |

## Import and export

| | xcp-manager | XenCenter |
|---|:---:|:---:|
| .xva files | ✅ | ✅ |
| OVF and OVA packages, disk images (VHD, VMDK) | ✅ | ✅ |
| Disk images from Hyper-V, Proxmox, KVM and VirtualBox (VHDX, QCOW2, VDI), and VMware .vmx | ✅ | ❌ |
| VMs made from those files (.ova, .ovf, .vmx, .vmdk, .vhd, .vhdx, .qcow2, .vdi, .img), their disks copied in through your computer (XenCenter: VMware VMs through its Conversion Manager appliance) | ✅ | ✅ |

## Storage

| | xcp-manager | XenCenter |
|---|:---:|:---:|
| How full each storage is; the pool's default | ✅ | ✅ |
| New NFS storage | ✅ | ✅ |
| New SMB, iSCSI, Fibre Channel or GFS2 storage | ❌ | ✅ |
| ISO libraries (NFS or SMB) | ✅ | ✅ |
| Upload ISO files (from this computer or a link), delete them | ✅ | ❌ |
| Repair storage that isn't mounted | ✅ | ✅ |
| See that storage stopped answering (a rescan waiting for minutes) | ✅ | ❌ |
| Reconnect it, so every server looks its address up again (XenCenter: Detach, then Repair) | ✅ | ✅ |
| Change an NFS storage's address, its disks kept | ✅ | ❌ |
| Free a server stuck on the old address from the same window (its console, the command typed) | ✅ | ❌ |
| Mount it again by itself, once the NAS is back | ✅³ | ❌ |
| Reclaim freed space | ❌ | ✅ |
| Detach or destroy storage for VMs | ❌ | ✅ |

## Networks

| | xcp-manager | XenCenter |
|---|:---:|:---:|
| Every network; a new one on a VLAN or private; MTU; edit (name, MTU, VLAN); delete | ✅ | ✅ |
| Bonds | ❌ | ✅ |
| SR-IOV | ❌ | ✅ |

## Watching

| | xcp-manager | XenCenter |
|---|:---:|:---:|
| Live load | ✅ | ✅ |
| Performance history, up to a year | ✅ | ✅ |
| Alerts, and dismissing them | ✅ | ✅ |
| Limits: CPU, network, disk, memory, storage | ✅ | ✅ |
| The pool emails its alerts | ✅ | ✅ |
| A storage-full alert on EXT, XFS, NFS or SMB storage (XCP-ng can't raise it there) | ✅³ | ❌ |
| Alerts on your phone: Telegram, ntfy, Discord, Home Assistant, webhooks | ✅² | ❌ |
| The pool checked every day against good practice, with why and what to do (the Advisor, in Claude's words) | ✅² | ❌ |
| A log of what was done | ✅ | ✅ |
| SNMP and NRPE monitoring | ❌ | ✅ |

## Notes

1. Linux has ready-made downloads: an AppImage, an .rpm for Fedora, a .deb for Debian and Ubuntu, and
   an Arch package. Windows has a portable .zip, not signed yet, so Windows shows a warning. macOS
   isn't built or tested: from source only (`cargo run --release`).
2. With the optional [Helper VM](../helper-vm/), a small VM in the pool; a pool's *Helper* tab
   shows it, and how to set it up.
3. While the app is open; always, with the Helper VM.
4. Built, but not tried on a real pool yet. Other rows come from the original app and haven't all
   been tried on XCP-ng yet.
5. Switch SSH On and Switch SSH Off are in a server's Actions. The app also switches SSH on by itself where it needs it
   (to look at a server's disks for *Whole disk*, for beta updates, and for a server's Terminal), after asking,
   and off again. Switching SSH on and off by hand, and for a server's Terminal, was tried on a real pool on
   Linux; not on Windows, and not the server's 1 hour timeout running out.
6. The app doesn't install them. The generalize script (Make Template shows its command) installs
   the guest agent from the guest tools ISO in the DVD drive, or from the system's package.
