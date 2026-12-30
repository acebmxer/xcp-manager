# xcp-manager

A desktop app for managing XCP-ng pools: browse servers and VMs, use their
consoles, and start, stop and move VMs.

It is a fork of
[Simple VM Manager](https://github.com/jpaferreira-git/simple-vm-manager) by
jpaferreira-git (MIT), starting from its version 1.33.0. It is not affiliated
with or endorsed by the makers of XCP-ng or XenServer.

**In development: nothing has been released.** The Windows build is untested.

## Downloads, once there are releases

An AppImage for Linux, RPM packages for Fedora, a .zip for Windows, and the
[Helper VM](helper-vm/README.md): a small VM that watches your pool and sends
alerts.

`SHA256SUMS` lists every file's checksum, and `SHA256SUMS.minisig` is its
signature. To check it with [minisign](https://jedisct1.github.io/minisign/):

```bash
minisign -V -P RWQZfXbBQ8hlJJXtkfqo/nBPFsywbtM1I4u0fAm5ieDfxGiw5a/BtvGz -m SHA256SUMS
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

`./install.sh` builds it and installs it for your user.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) and the
[Code of Conduct](CODE_OF_CONDUCT.md). Pull requests target `dev`. Bugs and
ideas go in the [issues](https://github.com/acebmxer/xcp-manager/issues); to
report a security problem, see [SECURITY.md](SECURITY.md).

## License

[MIT](LICENSE). The built-in Inter font is under the
[SIL Open Font License](assets/fonts/LICENSE-Inter.txt).
