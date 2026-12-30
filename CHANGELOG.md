# Changelog

All notable changes to xcp-manager are listed here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

### Added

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

- Started from Simple VM Manager 1.33.0 by jpaferreira-git, and renamed
  xcp-manager. It keeps its own settings folder and saved passwords, so it can be
  used next to the original.
- The app looks for new versions in this repository. It does not install them
  itself yet.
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
