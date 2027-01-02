# Changelog

All notable changes to xcp-manager are listed here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

### Added

- The pool's Helper tab has three buttons for its Helper VM, each asking first (#19): **Stop** pauses its work (checks, alerts, starting VMs in order; the VM keeps running) and becomes **Start**; **Reinstall** installs it again from GitHub with its settings kept, and opens its Terminal with the commands to run by hand if it doesn't answer; **Unregister** turns it off and clears everything it left in the pool, alert settings included, and VMs it started in order start with their server by themselves again. The VM stays unless "Delete the VM too" is ticked, which is offered only when the app is sure which VM it is, and then deletes its disks too. A Helper VM that no longer answers can still be unregistered. They need Helper VM 0.4.0, which **Update it** brings; an older one says so, and View only blocks them.
- Colors for Nebula, in Settings, Appearance, under Design: Default, Nord, Solarized, Dracula and Monokai, each in light and dark. Only colors change; the layout stays. Picked at once and kept, also while another design is chosen. Nord and Monokai have no light version of their own, so theirs were made from their colors. Solarized's blue and green are made easier to read (same hue, lighter in dark, darker in light); its other colors are the published ones. The sets' licenses are in `assets/colors`.
- Power buttons beside Console and Terminal, in every design, always in the same places and grayed out when the state doesn't allow them: a VM has Shut Down (Start while it's off), Reboot and Suspend (Resume while it's suspended); a server has Shut Down (Power On while it's off) and Restart. Icons in the colors of the Actions entries; the name, and why when it's grayed out, on hover. They do what the entries in Actions do, with the same question first. Actions is unchanged.
- A choice of design in Settings, Appearance, for the whole window, each in light and dark: **Nebula** (now the default: the buttons in a menu down the left side, round cards, rings for shares of a whole, the app's icon at the top), **Ember** (square and compact, a strip and a row of buttons along the top, figures in the monospace font, a status line), **Evergreen** (rounded cards floating on the page, a round bar of buttons), and **Original**, the look of earlier versions. The three new ones draw the window's title bar themselves (move, maximize by double click, resize from every edge). More designs can be added.

### Fixed

- Nothing changes on screen: the code is arranged so GitHub's code scanning no longer mistakes text boxes, test passwords, the update signature's public label and the Helper VM's prompts for leaked secrets. The Helper VM (version 0.4.1) also refuses anything older than TLS 1.2 when it reads a server's certificate.
- In Nebula, a thin line ran across the Home page just under the server cards; it is gone. It was there on every system.
- The arrow and the icon of the selected row in the tree are drawn in the row's text color, so they stay readable in every color set (Solarized's dark row had them nearly invisible).
- A pool's servers were listed in no useful order (by their internal reference), so the coordinator could come after the others. It is now listed directly below its pool, and the other servers after it by name, in the tree, on Home and on the pool's pages; this was so on every system.
- The window's size wasn't remembered on Wayland desktops (KDE, GNOME), where the desktop can't tell an app where its window is; it is now, and opens at 1430 x 940 (or what the screen holds) when nothing is saved.
- Settings said "colours" and one message "cancelled"; they now use American spelling, as the rest.

### Changed

- The graphics library is updated (eframe and egui 0.32 to 0.38, wgpu 30). Buttons, corners,
  spacing and animations keep their look; text is drawn by a new engine, a little sharper and
  about 2-3% narrower, so a few lines wrap in another place.
- The window's title bar follows the light or dark theme chosen in the app.
- On Linux, text selected in a text field goes on the middle-click clipboard (not a password
  field, not the Terminal).
- Japanese, Chinese and Korean text is shown with the computer's own fonts, in the Terminal too;
  without fontconfig and a CJK font it still shows as squares. The deb, rpm and Arch packages
  now depend on fontconfig.

## [0.2.0] - 2027-01-01

A Terminal for VMs and servers, and Open in, for SSH; Ctrl+Shift+V and Screenshot in the console; the
window opens where it was closed, and can't be made too small. Tried on Linux (KDE Plasma on Fedora);
nothing has been tried on Windows yet.

### Added

- A Terminal for a VM that runs (#15), a button beside Console: logs in over SSH with a username and a
  password asked each time (the last username is kept until the app closes), and gives its command
  line in the app, through the computer's own `ssh` program (on Windows, the OpenSSH Client), with
  colours, 5,000 lines of scrollback, and text that is copied by selecting it. Ctrl+Shift+C and
  Ctrl+Shift+V copy and paste, Ctrl+C stops a command, and the app's shortcuts are off while it has
  the keys. The session goes on while another tab or VM is shown, and ends with Close Terminal,
  `exit` or the VM going off; the VM's key is remembered at the first login. The password reaches
  ssh through its environment only. View only turns it off. Where there's no `ssh`, the tab says
  how to get it. It has an icon font built in (Symbols Nerd Font Mono, about 2.6 MB), so the icons of
  prompt themes (Oh My Zsh, Powerlevel10k, Starship) show. The screen is dark in both themes. A program that asks for the
  mouse (vim, tmux, htop) gets clicks, drags and the wheel, and Shift selects text as usual; View only
  lets none through. A right-click in the terminal opens Copy and Paste (Shift+right-click while a
  program has the mouse). Line-drawing and block characters are drawn by the app, so they join up at any
  size and none shows as a square; dashed ones are drawn as dashes, each dash and each gap at least one whole pixel
  wide and as thick as the next, so they show in small cells too. Tried on a real VM on Linux: logging in,
  the mouse, the drawn lines and the right-click menu. Not tried on Windows.
- Saved logins in the Terminal: a **Save in the keychain** tick on the login form (off by default)
  keeps the password under the address and the username, in the system's keychain; opening the
  Terminal again fills in the last one used and waits for Connect. With several usernames at an
  address, a **Saved** list offers them, the last used first, and **Forget** removes one. An SSH
  key can be imported (the private key file, and its public key beside it or chosen by hand); it is
  kept in the keychain too, with its passphrase only if that is ticked. With a key and a password
  both, the key is tried first. ssh needs a key as a file: one is made in a folder only this
  account can read, and it is removed as soon as ssh has read it, when the login fails or is
  cancelled, when the session ends, and at the app's next start if it was left. A saved password, key
  or passphrase never goes in a log, an error text, a command line or the settings file; the app's
  own list of saved logins holds only the address, the username and whether there is a key. Open in
  still passes the address and username only. Tried on a real VM on Linux: saving a login, importing a key
  and Forget. Not tried on Windows; the key file's rights there aren't confirmed.
- A Terminal for a server (a tab beside Console, same login form, to its management address). If SSH
  is off on the server, it is switched on for the terminal and off again when the terminal closes or
  ends; if it was already on, it stays on. A crash ends it by the server's own SSH timeout (1 hour). SSH switched on by hand from Actions has no limit.
  Activities has a line each time SSH is switched on or off. Tried on a real server on Linux, with SSH off,
  switched on and off again, and the lines in Activities. Not tried on Windows; the server's 1 hour
  timeout running out has not been tried.
- Open in on a server with SSH off asks "SSH is off on this server. Switch it on? Switch it off again with
  Switch SSH Off in Actions when you're done, or it turns off by itself after 1 hour." Yes switches it on
  for 1 hour and starts the program; No does nothing; a failed switch says why and starts nothing.
  With SSH already on nothing is asked. Switch SSH Off in Actions puts the server's timeout back as it
  was before the hour; Switch SSH On has no limit. Activities and History have a line. Tried on a real pool
  on Linux, with the question; the hour running out has not been tried (#20).
- Switch SSH On / Switch SSH Off in a server's Actions: switches its SSH on (for good: its timeout is
  set to none) or off by hand, with a line in History and Activities. Greyed out with View only, and
  where the app can't switch SSH through the API (needs a root login and a version with the setting).
  If SSH is switched by hand while a Terminal that switched it on is open, the choice by hand stands
  when that terminal closes. Tried on a real pool on Linux.
- Open in, beside Connect and above a running terminal: starts the VM's SSH login in another program
  found on the computer (Termius, PuTTY, Konsole, GNOME Terminal, kitty and others; on Windows also
  KiTTY, MobaXterm, Tabby and Windows Terminal). It needs the address and the username; the other
  program asks for the password. An address or username with a leading dash or odd characters is
  refused. Off with View only. Termius is started first, and given the login once its window is up, if
  it was closed (it ignores a login given at its start). Tried on Linux with Konsole and Termius, from a VM and
  from a server; PuTTY and the Windows programs are not tried yet (#20).
- Ctrl+Shift+V in a VM's console (#16) pastes this computer's clipboard, the same as Actions: pasted with
  guest tools, typed without. The keys aren't sent to the VM. With no text on the clipboard a note
  says so. View only blocks it. Plain Ctrl+V is unchanged (the VM's own clipboard). Tried on Linux,
  typing at a Linux VM's login prompt; not tried on Windows, or pasting into a Windows VM with guest tools.
- Screenshot, in a VM's console (#17): a camera icon to the right of the clipboard icon and an entry in
  Actions, above the clipboard ones. A small window shows the VM's screen alone, with Copy (to
  this computer's clipboard; on Wayland it goes through X11, so Save as PNG is there when it
  doesn't paste) and Save as PNG. View only doesn't block it, since nothing is sent to the VM. Tried on Linux, on KDE with
  Wayland: the window, Copy (pasted as a file in the file manager) and Save as PNG; not tried on Windows.

### Changed

- A single server is its own pool, as it is on the server: the tree shows the pool with the server under
  it (the pool's name, or the server's when the pool has none), the server's role reads "Pool
  master", and it has Console, Terminal and its own Actions like any pool server; the pool has the
  pool's tabs and Actions, Disconnect included. The separate "Standalone server" display is gone.
- The pool's first server is called the pool master everywhere a person sees it (labels, role text,
  dialogs, tooltips, error texts, the demo and the manual), not the coordinator.
- The Helper page's Machine line shows the Helper VM's own release (like 0.3.1), not its internal
  program number; a helper that sends no release (the original's) still shows its version.
- sha2 (the certificate pins' and downloads' checksums) is updated to 0.11.
- The manual says Update it works from Helper VM 0.2.0 for full releases (0.3.1 for betas), and that
  it and the AppImage's self-update (from 0.1.0 to 0.2.0 beta 1) were tried on real systems.

### Fixed

- The AppImage stopped at start on an X11 desktop that doesn't have libxkbcommon-x11 (a plain Arch,
  say), with "Library libxkbcommon-x11.so could not be loaded". It has that library inside now
  (with libxkbcommon and libxcb-xkb, which it goes with), so nothing has to be installed. The
  other packages already asked for it. Windows doesn't use it.
- The notice after a Helper VM update ("Updated: the Helper VM is version …") stayed on the Helper tab and
  the Advisor page until the app was restarted. It has an x now, and goes by itself when you leave those
  two pages; the notice of an update that didn't work stays until you close it with the x (#18).
- The window opened on another monitor than the one it was closed on, also when the app restarted
  itself after an update. Its place is kept beside its size now, and it opens there again, if that
  monitor is still there (otherwise the desktop chooses). It works on Windows, on X11 and on KDE
  with Wayland (where the app can't place its own window, so it asks KDE's window manager for a
  moment through a short script that is taken out again, and only for its own window). Other
  Wayland desktops, GNOME for one, choose the place themselves. Two monitors were tried on KDE with
  Wayland; X11 was tried with one screen; Windows has not been tried (#24).
- The window could be made so small that things were cut off or lost (at the smallest size the Console
  and Terminal buttons were gone). It can't be smaller than 1430 x 740 now, and a smaller size saved
  by an earlier version opens at that. On a screen that can't hold it (a 1366-pixel laptop screen, or
  1920 pixels at 150%), the smallest size is what the screen holds, less its title bar and panels (#22).
- On All servers, the History table showed one line with empty space below it, and scrolled inside
  that little room. It uses the height the window has now (#23).

## [0.1.0] - 2026-12-31

The first full release of xcp-manager: Simple VM Manager 1.33.0, made for XCP-ng and Xen Orchestra
only and tested on XCP-ng 8.3. The Windows files are not signed yet.

### Added

- Signed by GitHub too: GitHub signs every release file, so you can check with
  `gh attestation verify` that a download was built from this repository. The README says how.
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
  anything if the server is already in
  maintenance mode, or if a server of the pool isn't up, enabled and live while high availability
  is on. The pool's coordinator always goes first: the other servers' Update buttons stay off, and say
  why, until it has been read, is on, has no updates waiting and no restart pending; a failed install puts the server back as it was. It is off while View only is on.
- A rolling pool update for XCP-ng: one button in the Updates window updates the whole pool, the
  coordinator first, then each other server with updates waiting (or a restart owed), one at a
  time, each as its own Update button does it. Everything is checked before the first server is
  touched (maintenance mode, high availability's conditions). It stops at the first
  failure, leaves the servers after it alone and says which are done and which aren't. The window
  lists the running VMs that have an ISO mounted, and a tick, on by default and can be unticked, ejects them right
  before the first server goes into maintenance mode (one that can't be ejected stops it before any
  server is touched). It is off
  while View only is on.
- Mounted ISOs, on the ISO Library page, above the files: every VM with an ISO in its DVD drive, on
  or off (templates and snapshots aren't listed), with the server it runs on, or Off, and the
  ISO. Each line has an Eject button for that VM; Eject all asks once first, says how many VMs, and
  warns that a VM still installing from its ISO loses it. If some can't be ejected the others
  still are, and a message names the ones that failed and why. Both are off while View only is on,
  which still shows the list. The rolling pool update's tick uses the same list.
- Beta updates for XCP-ng, for test systems and home labs: an Include beta updates tick in the
  Updates window, off every time it opens. Ticking it asks you to accept a warning first (never on
  a production system; no easy way back). With it on, the lists also show what XCP-ng's testing and
  candidates repositories offer, marked BETA, and the Update buttons and Update the pool install
  through SSH as root with yum (those two repositories turned on for that one command, the
  server's own files untouched) in place of the updater plugin; maintenance mode, the coordinator
  first, the restart, the VMs coming back and stopping at the first failure are the same. SSH
  that is off and can't be switched on, a wrong password or a login that isn't root is said before any server goes into
  maintenance mode. A connection that drops during the install is not taken for a finished one:
  nothing is restarted or put back, and it says what's left to do. It needs ssh on this computer
  (on Windows, the OpenSSH Client feature) and is off while View only is on.
- XCP-ng updates (one server or the whole pool, with or without beta updates) halt and ask when a
  VM can't move to another server, instead of only refusing. A window names each such VM, its
  server and why (its disks on the server's own storage, the do-not-migrate flag, a PCI device
  passed through, no room elsewhere, or whatever else the server says), and for each you choose:
  shut it down (started again once its server is back; a VM that can't be shut down cleanly says
  so, and is turned off only because you chose it), or, when its disks are on the server's own
  storage, move it with its disks to another server's storage while its server updates (moved
  back with its disks after). A VM flagged not to migrate is only ever shut down, never moved,
  even when its disks are on the server's own storage too; so is a VM tied to the server being
  updated (its affinity), and it starts again on that server. Cancelling changes nothing. For a pool it asks once, before any
  server is touched; a VM that can't move only later in the run is asked about then.
- XCP-ng updates with high availability on follow Vates' documentation instead of refusing: it is
  checked first that every server is up, enabled and live (else nothing is changed, naming the
  server); its settings (heartbeat storage, server failures to tolerate) are recorded; it is
  turned off once, right before the first server is touched, and kept off for the whole run; when
  the update is over and every server is back up, enabled and live, and the heartbeat storage is
  attached again, it is turned on again with the recorded settings (a few tries). If the update
  stops half way it is turned on again only under the same conditions; otherwise, or if turning it
  on fails, it stays off and the result and the list of what's left say so plainly. Cancelling
  the question about VMs that can't move leaves it as it was. Both steps are in the progress list,
  and the Updates window says it will happen. The Rolling Pool Upgrade is unchanged.
- XCP-ng updates ask first: Update on a server and Update the pool each show what will happen
  (the servers in order, the coordinator first; how many updates, the beta ones included when
  ticked; maintenance mode and the VMs moving and coming back; the restart; the ISOs ejected
  first when ticked; high availability turned off and on again when it is on) and start only
  when you confirm. Cancel or Esc changes nothing and goes back to the Updates window.
- Schedule update works for an XCP-ng pool: next to Update the pool, pick a day and time, with
  the option to keep the computer awake. Scheduling shows what Update the pool would do, plus the
  day and time and what the schedule needs, and asks you to confirm; it doesn't ask again when
  it starts. At that time the servers' updates are read again (the beta ones too, over SSH, if
  Include beta updates was ticked when scheduled) and the same rolling update runs: coordinator
  first, maintenance mode, always restarted, high availability off and on, all the usual checks
  and refusals. Eject ISOs is kept as ticked when scheduled. If nothing is waiting it says so in
  Activities and changes nothing. The app has to be open and connected then; a VM that can't
  move brings up its question before any server is touched, and the update waits for your
  answer. A time that passes with the app closed or the computer asleep is treated as for
  XenServer: it doesn't start hours late, and says why. The Updates window shows, changes and
  cancels it; updating the pool by hand cancels it. The saved schedule holds only the day and
  time, the server's address and the two ticks, never a password: SSH for beta updates uses the
  login's password the app already holds while connected.
- View only: nothing that changes a server or a VM is sent, and consoles take no
  keys or clicks. It is on until turned off in Settings.
- A Linux AppImage, packages for Fedora (`.rpm`), Debian and Ubuntu (`.deb`) and Arch
  Linux, and a Windows .zip, built by the release workflow. One package serves every
  supported version of its distro, and each is installed and opened there before a
  release.
- Releases are signed with xcp-manager's own update key (`SHA256SUMS.minisig`), and the
  app has the public half built in, ready for installing updates itself.
- The Helper VM, in place of the original's, under its names (`svm-helper`). The app's "Update it" button
  updates it, from signed releases only, and takes beta releases too when "Include beta versions"
  is ticked in Settings, Updates (a helper must already be at 0.3.1 for that). The app's setup
  commands install it, checking its signature first. Its setup signs in to Claude with a link
  and a code pasted into the terminal, with no QR code (#6).
- The AppImage puts itself in the app menu, with its icon, the first time it is started,
  and the entry follows when the AppImage is moved or a newer one is started. Wayland
  desktops then show the app's icon in the window's title bar (#4).

### Changed

- Whole disks and beta updates work on a server with SSH turned off, as XCP-ng 9 has it by
  default: the app switches SSH on through the pool's own API (host.enable_ssh) just for the look
  or the update, and off again after, however it ends. Finding a server's disks asks once first,
  and No uses the server's console as before; beta updates are covered by the warning accepted
  when ticking Include beta updates (the confirmations say so). SSH that was on stays on. While
  it's on the server's own SSH timeout is set a little past the job, so a server the app lost
  switches it off itself, and the old timeout is put back. If it can't be switched off the app
  says so with the server's name. A version without these calls, or a login that isn't root,
  gets the console way and the message it got before. Nothing is switched on while View only is
  on. The pool's API still can't say what is on a disk (XCP-ng's plugins list disks without their
  signatures), so the checks that keep a server's own disks from being offered are unchanged.
- The Linux command of Make Template installs XCP-ng's guest agent as XCP-ng's docs and the
  author's other tools do, in place of downloading XenServer's from xenserver.com: from the
  guest tools ISO in the VM's DVD drive (its installer, else the archive on it), else from the
  system's own package (with EPEL first on Rocky, Alma and RHEL). An agent already on the VM is
  left alone. With no ISO and no package it says so and goes on with the rest.
- The app's texts, the package descriptions and the Helper VM's name its product XCP-ng, where
  they said XenServer or XenServer / XCP-ng: messages, file-dialog names, the About text, the
  consoles' server labels, the console's copy-and-paste texts ("guest tools" in place of
  "XenServer VM Tools"), the Helper VM's texts and the code's comments. XenServer's own names, like
  its update channel and the web addresses of its documents, stay.
- Rolling Pool Upgrade's window and its "Before you start" notes speak of XCP-ng only.
- The built-in demo pool is an XCP-ng 8.3 pool: its servers say XCP-ng, and its Updates window lists
  XCP-ng's packages, where it showed XenServer's updates.
- Started from Simple VM Manager 1.33.0 by jpaferreira-git, and renamed
  xcp-manager. It keeps its own settings folder and saved passwords, so it can be
  used next to the original.
- Looking for a new version when the app starts is off until it's turned on in Settings.
- Rolling Pool Upgrade's texts speak of XCP-ng as well as XenServer.
- Newer window and password libraries (egui and eframe 0.29 to 0.32, keyring 3 to 4), which clears
  the five security warnings the build had to skip. The app looks and works as before; the one
  difference is that curves of a quarter or half a pixel (a few corner radii and margins) are now
  whole pixels. Saved passwords stay in the keychain under the same names.
- The window opens tall enough to show all of Settings (but never bigger than the screen), and
  opens at the size it was last left at. A window that is too short for a dialog now scrolls it
  (Settings and the pool's Updates keep their buttons in view; every other dialog scrolls whole). A maximized window isn't remembered as the normal size.
- Settings and About say what kind of install this copy is after the version ("0.1.0 beta 7,
  AppImage"; Fedora package, Debian package, Arch package or Windows), also where it can't update
  itself. A copy built from the source shows only the version.
- The generalize scripts name xcp-manager and link to its repository, not the original app's, and
  the command in their README fetches this project's script. The page comparing the app with
  XenCenter describes xcp-manager and XCP-ng.

### Removed

- The XenServer license pages: the License window, its rows and warnings in the pool's
  pages, and its part of Settings. XCP-ng's features are free (Vates sells support), so there is
  nothing to license.
- Bringing VMs over from a VMware or Proxmox server. VM Conversion still reads disk
  files: .ova, .ovf, .vmx, .vmdk, .vhd, .vhdx, .qcow2, .vdi and .img.

### Fixed

- The window and taskbar show the app's icon instead of a plain "e" (#4).
- The Windows `.exe` has the app's icon in File Explorer (#4).
- In the beta RPM packages, Make Template's command downloads its script from that beta,
  not from a version that isn't released yet (#7).
- The Arch package brings in `libxkbcommon-x11`, without which the app ended as it
  started on X11 (#8).
