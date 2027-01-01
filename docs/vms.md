# VMs and their consoles

Most changes need [View only](connecting.md#view-only) off.

## Find a VM

Pick it in the list on the left. Its tabs are **Overview**, **Performance**,
**Snapshots**, **Console**, **Terminal**, **History** and **Details**. Console and
Terminal are buttons at the end of the row, beside **Actions**.

## Start, stop and more

Open **Actions** beside the tabs:

- **Start**, **Shut Down**, **Reboot**, **Suspend**, **Resume**
- **Force Shut Down**, **Force Reboot**: like pulling the power plug
- [**Take Snapshot…**](snapshots.md)
- **Migrate to Server** (while it runs) and **Move…**
- **Copy VM…**, [**Make Template…**](templates.md), **Convert to Template…** (VM off)
- **Export to a File…**
- **Delete VM…**: asks first, and whether to delete its disks too

CPUs, memory, boot order, disks, the DVD drive and network cards are on the
**Overview** tab. Some need the VM shut down; the app says so.

## Make a new VM

- From an ISO file: click **New VM** at the top.
- From a template: see [Templates](templates.md).

## Use the console

Open the VM's **Console** (the button beside **Actions**, or the tab).

The clipboard works differently for each kind of VM:

- **Out of the VM:** text copied in a Windows VM with guest tools comes to your
  computer's clipboard. A Linux VM's console can't do this. The tick **Put
  what's copied in a console on this computer's clipboard** is in **Settings**.
- **Into a Windows VM with guest tools:** **Actions**, **Paste the clipboard**.
- **Into anything else:** **Actions**, **Type the clipboard**. It types your text
  one key at a time. Use it also when pasting does nothing, or at a login screen.
  Type one line at a time: a line typed while the last command still runs can
  lose letters.

**Ctrl+Shift+V** in the console does the same as those two: it pastes your
clipboard on a VM with guest tools and types it on any other. An empty
clipboard, or one holding a picture, shows a note and sends nothing. View only
blocks it. Plain Ctrl+V still pastes the VM's own clipboard, not yours.

Also in **Actions** while the console is open: **Send Ctrl+Alt+Del** and **Send
other keys** (Windows key, Alt+Tab, Linux text consoles and others).

If the mouse is held by the console, press Ctrl+Alt to get it back.

## Take a screenshot of a VM's screen

While the console is open, click the camera icon to the right of the clipboard
icon in the row above the console, or **Actions**, **Screenshot**. A window shows
a picture of the VM's screen as it was when you clicked, without the app around
it.

- **Copy** puts the picture on this computer's clipboard, to paste into a chat
  or a document. On Windows and on Linux with X11 this works as usual. On a Wayland
  desktop it goes through X11 (XWayland), so if pasting gives nothing, use
  **Save as PNG** instead.
- **Save as PNG…** asks where, and suggests your Downloads folder and the VM's
  name.

A screenshot sends nothing to the VM, so it works with **View only** on.

## Use a terminal (SSH)

**Terminal**, the button beside **Console**, logs in to a VM that runs and gives
you its command line, like an SSH program. It needs the VM to run an SSH server
that takes a password, and this computer to have an `ssh` program: the OpenSSH
client. Where it's missing, the tab says how to get it (on Windows: Settings,
System, Optional features, OpenSSH Client).

1. Open **Terminal**. The address is the VM's first one that its guest tools
   report; if it has several, pick another below the box. With no guest tools, type
   the address.
2. Type the username and password, then **Connect**. They are asked each time,
   and the app remembers only the last username until it closes. The password
   goes to `ssh` through its environment: never on a command line or in a file.
3. The first time you log in to a VM, its SSH key is remembered (in
   `vms_known_hosts`, in the app's settings folder) and the terminal says so.
   After that, a VM whose key changed is refused. If you reinstalled the VM, remove its line from that
   file.

What it does:

- Selecting text with the mouse copies it. Double-click selects a word and
  triple-click a line. **Ctrl+Shift+C** copies too, and **Ctrl+Shift+V** pastes
  this computer's clipboard. Several lines go in at once, with no warning.
- **Ctrl+C** stops a command, as in any terminal. Every other key goes to the VM:
  the app's own shortcuts (Ctrl+B and the like) are off while the mouse is over
  the terminal.
- The screen is dark in both themes, so the colours programs use read the same
  in the light theme; the login form and the strip above it follow the theme.
- A right-click opens a small menu with **Copy** (greyed out while nothing is
  selected, and it keeps the selection) and **Paste** (the same as Ctrl+Shift+V;
  greyed out with View only). When a program has asked for the mouse, the
  right-click goes to the program; hold Shift to get the menu.
- A program that asks for the mouse (`vim`, `tmux`, `htop`, `mc` and the like)
  gets clicks, drags and the wheel. Hold **Shift** to select text as usual. With
  no program asking for it, the mouse selects and the wheel goes back, as below.
  **View only** lets no mouse through.
- Lines, corners and blocks (the frames of `htop` or `mc`, shades, half blocks)
  are drawn by the app itself, so they join up at any text size.
- The mouse wheel goes back up to 5,000 lines; Shift+Page Up and Page Down too.
  Ctrl and the mouse wheel change the text size. Typing takes you back to the
  bottom.
- The session goes on while you look at another tab or another VM. It ends with
  **Close Terminal**, with `exit`, when the VM goes off, or when the app closes.
  One terminal per VM. If the connection is lost, the tab says why and
  **Reconnect** asks for the password again.
- The demo server's VMs have no terminal.

**Open in** (the drop-down beside **Connect**, and again above a running terminal)
starts the same login in another program found on this computer, and the app's own
terminal is not used. On Linux it looks for Termius (also the Flatpak one), PuTTY,
Konsole, GNOME Terminal, Ptyxis, kitty, Alacritty, WezTerm, Tilix, Xfce Terminal,
foot and xterm; on Windows for Termius, PuTTY, KiTTY, MobaXterm, Tabby, WezTerm,
Windows Terminal and a plain console window. Only the ones that are installed
are listed. It needs the address and the username, and is greyed out until they
are filled in (hover says what is missing). The other program asks for the
password itself, and has its own list of known machines: the app's is not used.
Termius takes a login only from a copy that is already running, so when it is
closed the app starts it, waits until its window is up (up to 40 seconds, and
three seconds more), and then sends the login once; the app stays usable while
it waits. If Termius is slow and the wait runs out, the login is sent anyway and
Termius may ignore it: pick it again. It is off with **View only**, and for the
demo server. The app writes no line in
Activities for it and doesn't remember the program.

**View only** turns the terminal off: nothing is typed or pasted, and no login is
made.

Not there yet: a saved login, using an SSH key, and a terminal for a server.
Japanese, Chinese and Korean text shows as squares (no font for it is built in),
and bold text is a brighter colour, not thicker letters.

## Tried on a real pool

- **Type the clipboard**, one line at a time.
- Cloud-init and guest tools from the ISO, both on Debian 13.
- A new Windows 11 VM with Secure Boot and a virtual TPM, up to the disk page of
  Windows setup.

**Terminal** has not been tried on a real VM yet, nor on Windows. **Open in** was run against Konsole, GNOME Terminal, kitty, Alacritty, Tilix, Xfce Terminal and xterm with a stand-in `ssh` only; Termius was tried on Linux with it already open (it logged in); with it closed, only a stand-in was tried. PuTTY and the Windows programs have not been tried. **Paste the clipboard** on a Windows VM has not been tried. **Screenshot** has
not been tried on a real console yet, and **Copy** has not been tried on Wayland
or Windows. The other actions on this page are not confirmed on a real pool.
