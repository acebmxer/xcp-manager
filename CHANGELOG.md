# Changelog

All notable changes to xcp-manager are listed here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

### Added

- The app updates itself, whichever way it was installed. Settings, Updates, has "Look for a new
  version when the app starts" and "Include beta versions", both off until turned on. A new version
  is offered in the Update window and installed when you click Update, after its checksum is
  checked against the signed `SHA256SUMS`; nothing unsigned is installed. The AppImage replaces
  itself; the Windows zip's files replace the program's in its folder (and are put back if
  anything fails, or said plainly if the folder can't be written to); the .rpm, .deb and Arch
  packages are installed by dnf, apt or pacman after the system's own password prompt, checked
  again as root on the very bytes installed, and nothing changes if the prompt is cancelled or the
  install fails. A copy built from the source is sent to the release page. With betas on it goes
  to the next beta, or to the stable version once that's out. With betas off it stays on stable
  versions, and a beta goes back to the last stable one (or stays, if none is out yet), a
  downgrade using the package manager's own downgrade. The version shows its beta number, like
  0.1.0 beta 4.
- The Updates window of an XCP-ng pool lists what each server has waiting: package,
  version, size and its newest change log entry, read through the server's own update
  plugin. Listing only looks, and works with View only on.
- An Update button next to each XCP-ng server with updates waiting. It puts the server in
  maintenance mode (marked as XenCenter does, its VMs moved to the other servers), installs
  its updates through the server's updater plugin, always restarts it, then takes it out of
  maintenance mode if it still is in it and brings its VMs back. It stops before changing
  anything if a VM can't move, if high availability is on, or if the server is already in
  maintenance mode. The pool's coordinator always goes first: the other servers' Update buttons stay off, and say
  why, until it has been read, is on, has no updates waiting and no restart pending; a failed install puts the server back as it was. It is off while View only is on.
- View only: nothing that changes a server or a VM is sent, and consoles take no
  keys or clicks. It is on until turned off in Settings.
- A Linux AppImage, packages for Fedora (`.rpm`), Debian and Ubuntu (`.deb`) and Arch
  Linux, and a Windows .zip, built by the release workflow. One package serves every
  supported version of its distro, and each is installed and opened there before a
  release.
- Releases are signed with xcp-manager's own update key (`SHA256SUMS.minisig`), and the
  app has the public half built in, ready for installing updates itself.
- The Helper VM, in place of the original's, under its names (`svm-helper`). The app's "Update it" button
  updates it, from signed releases only. The app's setup
  commands install it, checking its signature first. Its setup signs in to Claude with a link
  and a code pasted into the terminal, with no QR code (#6).
- The AppImage puts itself in the app menu, with its icon, the first time it is started,
  and the entry follows when the AppImage is moved or a newer one is started. Wayland
  desktops then show the app's icon in the window's title bar (#4).

### Changed

- Rolling Pool Upgrade's window and its "Before you start" notes speak of XCP-ng only.
- Started from Simple VM Manager 1.33.0 by jpaferreira-git, and renamed
  xcp-manager. It keeps its own settings folder and saved passwords, so it can be
  used next to the original.
- Looking for a new version when the app starts is off until it's turned on in Settings.
- Rolling Pool Upgrade's texts speak of XCP-ng as well as XenServer.

### Removed

- The XenServer license pages: the License window, its rows and warnings in the pool's
  pages, and its part of Settings. XCP-ng has no license.
- Bringing VMs over from a VMware or Proxmox server. VM Conversion still reads disk
  files: .ova, .ovf, .vmx, .vmdk, .vhd, .vhdx, .qcow2, .vdi and .img.

### Fixed

- The window and taskbar show the app's icon instead of a plain "e" (#4).
- The Windows `.exe` has the app's icon in File Explorer (#4).
- In the beta RPM packages, Make Template's command downloads its script from that beta,
  not from a version that isn't released yet (#7).
- The Arch package brings in `libxkbcommon-x11`, without which the app ended as it
  started on X11 (#8).
