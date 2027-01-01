# Installing and updating

Written for version 0.2.0. Which kind of install a copy is (AppImage, Fedora package,
Debian package, Arch package or Windows) is shown after the version number in
**Settings** and in **About this app**.

## Install

Get the file for your system from the releases page. The list of files, the
install commands and how to check a download are in
[Downloads](../README.md#downloads).

- **AppImage:** make it executable and start it. It adds itself to your app menu.
  Move it where you want it first, to a folder you can write to, so it can update
  itself. If you move it later, start it once from the new place.
- **Windows:** unzip it into a folder you can write to and start
  `xcp-manager.exe`. It isn't signed yet, so Windows may show "Windows protected your
  PC": click **More info**, then **Run anyway**.
- **From the source:** see [Build it](../README.md#build-it).

Then [connect to your pool](connecting.md).

## Update

Looking for new versions is off until you turn it on.

1. Click **Settings** (the gear).
2. Under **Updates**, tick **Include beta versions** only if you want betas, which
   are for testing. Without it you're offered full versions only.
3. Click **Check now**, or tick **Look for a new version when the app starts**.
4. When a new version is offered, click **Update**.

The download is installed only if its signature checks out. What happens then
depends on how you installed:

| Installed as | What Update does |
|---|---|
| AppImage | Replaces the AppImage and opens the new one |
| Windows zip | Replaces the files in its folder and opens it again |
| `.rpm`, `.deb`, Arch package | dnf, apt or pacman installs it, after your computer asks for your password |
| Built from the source | Nothing: you're sent to the release page |

Your servers and settings stay.

If **Include beta versions** is off and you run a beta, you're offered the last
stable version instead.

## Tried on a real system

The app updated itself as an AppImage (from beta 7 to 0.1.0, and from 0.1.0 to 0.2.0 beta 1) and as the
Fedora package. Updating itself on Windows, Debian or Arch has not been tried.
