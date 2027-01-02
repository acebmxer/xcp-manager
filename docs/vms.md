# VMs and their consoles

Most changes need [View only](connecting.md#view-only) off.

## Find a VM

Pick it in the list on the left. Its tabs are **Overview**, **Performance**,
**Snapshots**, **Console**, **Terminal**, **History** and **Details**. Console and
Terminal are buttons at the end of the row, beside **Actions**.

## Start, stop and more

Icons left of **Console** do the most used ones, always in the same three places for a VM, and
grayed out when its state doesn't allow them (the name, and why, show when the mouse is over
one; each asks first, as in **Actions**):

1. **Shut Down** while it runs, **Start** while it is off (grayed out while it is suspended).
2. **Reboot** (grayed out unless it runs).
3. **Suspend** while it runs, **Resume** while it is suspended (grayed out while it is off).

A server has two: **Shut Down** (**Power On** while it is off) and **Restart** (grayed out while
it is off).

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
2. Type the username and password (or import a key, below), then **Connect**.
   They are asked each time unless you tick **Save in the keychain**, and the
   app remembers only the last username until it closes. The password goes to
   `ssh` through its environment: never on a command line or in a file.
3. The first time you log in to a VM, its SSH key is remembered (in
   `vms_known_hosts`, in the app's settings folder) and the terminal says so.
   After that, a VM whose key changed is refused. If you reinstalled the VM, remove its line from that
   file.

**Saved logins.** Tick **Save in the keychain** (off by default) before
**Connect** to keep the login in the system's keychain (on Linux, the Secret
Service: GNOME Keyring or KWallet; on Windows, the Credential Manager). It is
kept under the address and the username. The next time the Terminal opens, the
last login used at that address is filled in and waits for **Connect**. With
several usernames at one address, **Saved** beside the username lists them, the
last used first. **Forget** removes the login from the keychain. The app's own
list of saved logins (`terminal_logins` in the settings folder) holds only the
address, the username and whether a key is saved. **Open in** never passes a saved
password or key.

**SSH keys.** **Choose private key…** takes a private key file (OpenSSH or PEM); its
public key, if it sits beside it as `name.pub`, is taken too, or choose it with
**Choose public key…**. If the key has a passphrase, type it (it is asked each
time; **Save the key's passphrase too** keeps it, off by default). The key is kept
in the keychain only with **Save in the keychain**. With a key and a password, the key is
tried first, then the password. `ssh` needs a key as a file, so the app writes one in a
folder only your account can read and removes it as soon as `ssh` has read it, when the
login fails or is canceled, when the session ends, and when the app closes. If the app
was killed, the next start removes what was left.

**A server's terminal.** A server has a **Terminal** too, to its management address,
with the same login form (the username starts as `root`). If SSH is switched off on the
server, the app switches it on for the terminal and off again when the terminal is
closed or has ended; a server with SSH already on is left as it is. If the app is lost
meanwhile, the server's own timeout (1 hour) switches SSH off. **Activities** has a line
each time SSH is switched on or off there. It is shown for a server that answers.

**Switching SSH by hand.** A server's **Actions** has **Switch SSH On** (or **Switch SSH Off**
while it is on). Switched on this way, SSH stays on until you switch it off: the
server's own timeout is set to none. It needs a root login and a server version that
has the setting, and it is greyed out with View only (and says why). There is a line
for it in **History** and **Activities**. If you switch SSH by hand while a
Terminal that the app switched SSH on for is open, what you chose stands when that
terminal closes: the app doesn't switch it off.

**Open in on a server with SSH off.** The other program needs SSH too, and the app can't
tell when that program is closed. So when you pick a program in **Open in** on a server and
its SSH is off, the app asks "SSH is off on this server. Switch it on?". **Yes** switches it
on for 1 hour (the server's own timeout then switches it off) and starts the program once it is on;
**No** does nothing. If it can't be switched on, it says why and starts nothing. You can switch it
off sooner with **Switch SSH Off** in **Actions**; that also puts the server's timeout back as it
was before the hour. **Switch SSH On** in **Actions** after that has no limit, and the hour is
gone. If SSH is already on (a Terminal in the app switched it on, or you did), nothing is asked and
the program starts. There is a line in **History** and **Activities**. XenServer's manual says that
switching SSH off refuses new logins and doesn't end open ones; it doesn't say the same for the
timeout running out, and that has not been tried here. The app never ends a session itself.

What it does:

- Selecting text with the mouse copies it. Double-click selects a word and
  triple-click a line. **Ctrl+Shift+C** copies too, and **Ctrl+Shift+V** pastes
  this computer's clipboard. Several lines go in at once, with no warning.
- **Ctrl+C** stops a command, as in any terminal. Every other key goes to the VM:
  the app's own shortcuts (Ctrl+B and the like) are off while the mouse is over
  the terminal.
- The screen is dark in both themes, so the colors programs use read the same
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
  are drawn by the app itself, so they join up at any text size; dashed lines
  are drawn as dashes.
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

With Termius you need no password or key in xcp-manager: leave them empty and
fill in only the address and the username. Termius opens at its own login step,
where you pick your SSH key from the list of keys saved in Termius (the **Public
Key** tab) and continue, or type the password (the **Password** tab). Both ways
work. That screen can look a little different from one time to the next.

**View only** turns the terminal off: nothing is typed or pasted, and no login is
made.

Japanese, Chinese and Korean text is drawn with a font of the computer itself, in the
terminal too, each character in its place on the grid. On Linux this needs `fontconfig` and
a CJK font (Noto Sans CJK, for one); without one the text shows as squares. Bold text is a
brighter color, not thicker letters.

## Tried on a real pool

- **Type the clipboard**, one line at a time.
- Cloud-init and guest tools from the ISO, both on Debian 13.
- A new Windows 11 VM with Secure Boot and a virtual TPM, up to the disk page of
  Windows setup.

**Terminal** (saved logins, keys and a server's terminal included) was tried on Linux, on a real VM and a real
server: logging in, the mouse, the drawn lines, the Copy and Paste menu, saving a login, importing a key and
Forget, and a server's terminal with SSH off, switched on and off again, with the lines in Activities. It has
not been tried on Windows, and the key file's rights there are not confirmed. **Switch SSH On** and **Switch
SSH Off** were tried on a real pool on Linux. **Open in** was tried on Linux with Konsole and Termius, from a
VM and from a server, including the question when SSH is off; with GNOME Terminal, kitty, Alacritty, Tilix,
Xfce Terminal and xterm it was run with a stand-in `ssh` only. PuTTY and the Windows programs have not been
tried, and neither has the hour running out. **Paste the clipboard** on a Windows VM has not been tried.
**Ctrl+Shift+V** was tried on Linux, typing at a Linux VM's login prompt, and **Screenshot** on Linux with
KDE and Wayland (the window, **Copy**, pasted as a file in the file manager, and **Save as PNG**); neither
has been tried on Windows, and **Copy** has not been tried on X11. The other actions on this page are not confirmed on a real pool.
