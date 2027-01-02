# xcp-manager

**Website:** [xcp-manager.com](https://xcp-manager.com/)

A desktop app for managing XCP-ng pools: browse servers and VMs, use their
consoles, and start, stop and move VMs.

It is a fork of
[Simple VM Manager](https://github.com/jpaferreira-git/simple-vm-manager) by
jpaferreira-git (MIT), starting from its version 1.33.0. It is not affiliated
with or endorsed by the makers of XCP-ng or XenServer.

**Tested on XCP-ng 8.3.** A pool on another version may work, but it hasn't been tried.

Some features have not been tried on a real pool yet. Each page of the manual ends with
what was and wasn't tried; the main ones are:

- A scheduled update, an update of more than one server, moving VMs during an update, beta
  updates and Rolling Pool Upgrade ([Updating servers and pools](docs/updating-servers.md)).
- Adding a whole disk to a VM, and taking it off ([Give a VM a whole disk](docs/whole-disks.md)).
- Making a template, and the Windows generalize script ([Make a template](docs/templates.md)).
- Paste the clipboard on a Windows VM, and most VM actions other than those listed on
  [VMs and their consoles](docs/vms.md).
- Reverting snapshots ([Snapshots and schedules](docs/snapshots.md)).
- The Helper VM's current Claude sign-in, its Helper and Advisor pages, and Update it
  ([The Helper VM](docs/helper-vm.md)).
- The app updating itself on Windows, Debian and Arch ([Installing and updating](docs/installing.md)).

## Manual

- [Installing and updating](docs/installing.md)
- [Connecting to a pool, and View only](docs/connecting.md)
- [VMs and their consoles](docs/vms.md)
- [Snapshots and schedules](docs/snapshots.md)
- [Updating servers and pools](docs/updating-servers.md)
- [Give a VM a whole disk](docs/whole-disks.md)
- [The Helper VM](docs/helper-vm.md)
- [Make a template](docs/templates.md)

## Downloads

On the [releases page](https://github.com/acebmxer/xcp-manager/releases):

- **Any Linux:** the `.AppImage` (x86_64). Make it executable and start it.
- **Fedora** 44 and 45: the `.rpm`, `sudo dnf install ./xcp-manager-*.rpm`
- **Debian** 12 and 13, **Ubuntu** 24.04 and 26.04: the `.deb`,
  `sudo apt install ./xcp-manager_*.deb`
- **Arch Linux:** the `.pkg.tar.zst`, `sudo pacman -U xcp-manager-*.pkg.tar.zst`
- **Windows:** the `.zip`. It is not signed yet, so Windows may stop it with "Windows protected
  your PC": click **More info**, then **Run anyway**.
- The [Helper VM](helper-vm/README.md): a small VM that watches your pool and
  sends alerts.

The `.rpm` and `.deb` come for x86_64 (`amd64`) and ARM (`aarch64`, `arm64`).

`SHA256SUMS` lists every file's checksum, and `SHA256SUMS.minisig` is its
signature. To check it with [minisign](https://jedisct1.github.io/minisign/):

```bash
minisign -V -P RWQZfXbBQ8hlJJXtkfqo/nBPFsywbtM1I4u0fAm5ieDfxGiw5a/BtvGz -m SHA256SUMS
```

GitHub also signs every file of a release after 0.1.0-beta.5. To check that a download was
built from this repository, with the [GitHub CLI](https://cli.github.com/):

```bash
gh attestation verify ./xcp-manager-*.rpm --repo acebmxer/xcp-manager
```

The AppImage adds itself to your app menu when you start it. To remove it, delete
the AppImage and `~/.local/share/applications/xcp-manager.desktop`.

## View only

xcp-manager starts with **View only** on: nothing that changes a server or a VM
is sent, and consoles take no keys or clicks. Turn it off in Settings.

With it off, connecting can change things by itself, as in the original: a VM
without a USB tablet is given one, and storage found unmounted is mounted again.

## Build it

With Rust installed, and on Linux the development packages for OpenSSL,
libxkbcommon, Wayland and X11:

```bash
cargo build --release --locked
```

`./install.sh` builds it and installs it for your user. On Arch Linux, `makepkg -si`
builds and installs the package.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) and the
[Code of Conduct](CODE_OF_CONDUCT.md). Pull requests target `dev`. Bugs and
ideas go in the [issues](https://github.com/acebmxer/xcp-manager/issues); to
report a security problem, see [SECURITY.md](SECURITY.md).

## License

[MIT](LICENSE). The built-in Inter font is under the
[SIL Open Font License](assets/fonts/LICENSE-Inter.txt). The built-in icon font for the
terminal (Symbols Nerd Font Mono) holds icon sets under several licenses, named in
[its license file](assets/fonts/LICENSE-NerdFontsSymbols.txt). The color sets
(Nord, Solarized, Dracula, Monokai) use the colors those projects publish, under
[their licenses](assets/colors/LICENSE-COLOR-SETS.txt).
