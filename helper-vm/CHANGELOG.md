# Changelog

## [Unreleased]

### Added

- Version 0.4.1 changes nothing you can see. The certificate it reads to pin a server never uses a TLS version older than 1.2, and setup asks for a password or a token through its own function (`ask_secret`) so typed secrets don't share a variable with other answers, which is what GitHub's code scanning read as a possible leak.
- The app's Helper page can Stop the helper (the VM keeps running; its checks, alerts and starting
  of VMs in order are paused until Start), Reinstall it (the same release is put in again, settings
  kept) and Unregister it (the service is turned off; the app clears what the helper left in the
  pool). The heartbeat says `controls`, `paused` and, on its last beat, `off`. This is version 0.4.0:
  a helper at 0.3.1 or older has to be updated once before these buttons work.
- The app's "Update it" button installs the newest signed release on the VM. Install this version
  by hand once; the button works from then on.
- Its releases are now attached to xcp-manager's releases.
- "Update it" takes beta releases when "Include beta versions" is ticked in the app's Settings,
  Updates, and full releases only when it isn't. `sudo svm-helper update --betas` does the same
  by hand. The signature is checked as before.
  This is version 0.3.1, so a helper already at 0.3.0 is offered it.

### Changed

- Named as the original is: `svm-helper` in place of `svm-vmhelper`. That is the command, the
  service, its user, `/etc/svm-helper`, `/opt/svm-helper`, `/var/lib/svm-helper`, the release
  files (`svm-helper.tar.gz`) and its signer name. A helper installed as `svm-vmhelper` (0.2.0
  or older) moves over by itself when setup runs or when it updates: its answers, the pool's
  password, Claude's sign-in, pinned certificates and state come along, and the old helper is
  removed once the new one runs. If it can't, the old one keeps working. Setup refuses to
  install over the original Simple VM Manager's own helper. Releases also carry
  `svm-vmhelper.tar.gz`, signed with the same key, so the older helpers can update into this one.
- Signing in with a Claude subscription is done in the terminal: setup shows Claude's link, and the
  code Claude gives is pasted back there. The QR code and the page the VM served are gone (#6).

### Removed

- Copying disks from VMware and Proxmox servers for xcp-manager's conversions, and the
  `svm-helper approve` command that went with it. The app no longer asks for it. Servers a
  0.2.0 helper had approved are forgotten when it moves over.

## [0.1.1] - 2026-12-28

### Fixed

- `sudo svm-vmhelper` works on Rocky and Alma. It answered "command not found", because `sudo`
  there doesn't look in `/usr/local/bin` (#8).
- The commands setup lists when it is done, and four other messages, show the `sudo` they need
  (#9).
- Setup no longer stops on Rocky and Alma 9 systems that have `curl-minimal`: it uses the `curl`
  that is there (#10).

## [0.1.0] - 2026-12-28

### Added

- First version: a helper VM for Simple VM Manager, adapted from the helper in Simple VM Manager
  1.33.0 (helper 2.5.0). It does what that one does: alerts, server and service checks, storage
  warnings, missed snapshot schedules, shared storage, VM start order, clocks, the Advisor, the
  weekly review, disk copies for VMware and Proxmox conversions, and Claude by subscription or
  API key.

### Security

- The pool's password and Claude's token or key are encrypted on the VM, and tied to its TPM when
  it has one. Alert tokens kept on the VM are encrypted too.
- Releases are signed. Nothing updates unless `sudo svm-vmhelper update` is run, and an unsigned
  or older release is refused.
- A VMware or Proxmox server's password is sent only after that server was approved on the VM.
- The sign-in page for Claude on a phone is encrypted.
- The service's commands need `sudo`.

### Fixed

- The problems found in the original helper are listed, with what was done about each, in
  [docs/original-issues.md](docs/original-issues.md).
