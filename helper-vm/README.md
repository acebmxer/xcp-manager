# svm-helper

A small Linux VM that looks after your XCP-ng pool from outside it, through the
pool's own API. Nothing is installed on the servers.

It is the Helper VM of [xcp-manager](../README.md). It was adapted from the helper that comes
with [Simple VM Manager](https://github.com/jpaferreira-git/simple-vm-manager), with a different
approach to passwords and updates, and is not made or supported by that app's authors.

## What it does

- **Every minute:** sends the pool's new alerts to Telegram, ntfy, Discord, Home Assistant or a
  webhook; checks each server; tells you when it can't reach the pool; watches the services you
  name; warns about full storage; runs a missed snapshot schedule once; mounts shared storage
  again; starts VMs in order after the pool starts.
- **Every hour:** checks the servers' clocks.
- **Every day:** the checklist for xcp-manager's Advisor page, explained by Claude.
- **Every week:** a health review, written by Claude or as a plain summary.
- **When the app asks:** checks now, sends a test.

Quiet hours hold alerts that aren't critical and send them when quiet hours end.

## Install

1. Make a small VM in the pool: Debian 12 or newer, Ubuntu 24.04 or newer, Fedora, Rocky or
   Alma 9 or newer, or Arch. 1 vCPU, 1 GB of memory and 8 GB of disk are enough. Give it a
   virtual TPM if your pool supports it.
2. In the VM, download the newest release and its signature:
   ```sh
   curl -fsSLO https://github.com/acebmxer/xcp-manager/releases/latest/download/svm-helper.tar.gz
   curl -fsSLO https://github.com/acebmxer/xcp-manager/releases/latest/download/svm-helper.tar.gz.sig
   ```
3. Check the signature with the release key:
   ```sh
   echo 'svm-helper-release ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIIR/n7Yh7sH02k20C5MD/Q2xTiVZH7P3xqfpQwfA6Edi' > signers
   ssh-keygen -Y verify -f signers -I svm-helper-release -n svm-helper-release \
     -s svm-helper.tar.gz.sig < svm-helper.tar.gz
   ```
   Go on only if it says `Good "svm-helper-release" signature`.
4. Unpack and run setup:
   ```sh
   tar -xzf svm-helper.tar.gz
   sudo bash svm-helper/setup.sh
   ```
5. Answer its questions: your pool, where alerts go, and Claude.

Use one helper per pool. A second one stands down, because two would overwrite each other's notes.

Up to version 0.2.0 this helper was called `svm-vmhelper`. Setup on a VM that has one moves it
over to `svm-helper`: your answers, the pool's password, Claude's sign-in, the pinned
certificates and its state come along, and the old service, user, folders and command are
removed once the new service runs. If it can't, the old one keeps working and nothing is removed.
The same happens when such a helper updates itself with **Update it**. The original Simple VM
Manager's own helper uses these names too, so setup stops without changing anything when it
finds that one.

## Commands

| Command | What it does |
|---|---|
| `sudo svm-helper status` | how it's doing, and what it did lately |
| `sudo svm-helper check` | one look now |
| `sudo svm-helper test` | a test alert to your channels |
| `sudo svm-helper review [--send]` | this week's review, now |
| `sudo svm-helper advise` | the Advisor's checklist, now |
| `sudo svm-helper xapi 'expr'` | one Python expression on the pool's API (`x` = `session.xenapi`) |
| `sudo svm-helper shell` | a Python shell on the pool's API |
| `sudo svm-helper trust` | pin the servers' certificates again, after you renew one |
| `sudo svm-helper setup` | the questions again |
| `sudo svm-helper update [--betas]` | install the newest signed release (`--betas`: a beta release too) |
| `svm-helper version` | its version |

`svm-helper`, the name the app's hints use, works too.

## Claude

Setup offers three choices: your Claude subscription (Pro, Max or Ultra), signed in on the web; an
Anthropic API key, billed per use; or off, and the weekly review is a plain summary.

To sign in with your subscription, open the link setup shows in any browser, approve, and paste the
code Claude gives you back into the terminal. Run setup over `ssh`, so you can copy the link.

**With Claude on, data about your pool goes to Anthropic:** server and VM names, VM
descriptions, server addresses, network names, storage and load figures, the text of alerts, and
what you wrote to the Advisor.

## Updating

```sh
sudo svm-helper update
```

Or press **Update it** on the app's Helper page, which does the same on the VM. It takes full
releases only, unless **Include beta versions** is ticked in the app's Settings, Updates: then it
takes the newest release, a beta too. On the VM, `sudo svm-helper update --betas` does the same.
The VM must already be at version 0.2.0 or newer for that, and at 0.3.1 or newer to take a beta: an
older one only knows the newest full release.

Nothing updates by itself. The release is refused if it is not signed with the release key or is
older than the one installed. Your answers stay.

On Rocky or Alma, 0.1.0 (then called `svm-vmhelper`) answers `command not found`. Update that
version with `sudo /usr/local/bin/svm-vmhelper update`; later versions don't need the path.

## Stop, Reinstall, Unregister

The app's Helper page has these three buttons (version 0.4.0 and later). The app asks through the
pool, the helper answers in its heartbeat (`controls`, `paused`, `off`). Stop pauses everything but
the heartbeat and the requests; Reinstall and Unregister are done by root through the same
`svm-helper-update.path` as Update it: Reinstall puts the newest signed release in again, Unregister
runs `systemctl disable --now svm-helper.service`. The app then clears what the helper left in the
pool. To do it by hand: `sudo systemctl disable --now svm-helper.service`. To put it on again:
`sudo systemctl enable --now svm-helper.service` (its request to be off is cleared by setup.sh).

## How it's kept safe

- The pool's password and Claude's token or key are encrypted on the VM and unlocked only for the
  service. With a virtual TPM they can't be read from a copy of the disk. **Without a TPM, someone
  with a copy of the whole disk can unlock them.** Root on the running VM can always read them.
- It talks to the pool over HTTPS with the servers' certificates pinned.
- The service runs as its own user, without root, in a systemd sandbox. Its commands need `sudo`.
- Where alerts go is kept in the pool's settings; each channel's token and address are in a XAPI
  secret that only a pool operator or above can read.

[docs/original-issues.md](docs/original-issues.md) lists what was changed from the original and
why.

## Releasing

Its files, `svm-helper.tar.gz` and its signature, are attached to xcp-manager's releases by the
release workflow, signed with the repository secret `RELEASE_SIGNING_KEY`. Without the secret a
release has no helper files. Its own version number is in [VERSION](VERSION).

## License

MIT, given as it is, with no warranty. See [LICENSE](LICENSE).
