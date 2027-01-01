# VMs and their consoles

Most changes need [View only](connecting.md#view-only) off.

## Find a VM

Pick it in the list on the left. Its tabs are **Overview**, **Performance**,
**Snapshots**, **Console**, **History** and **Details**.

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

## Tried on a real pool

- **Type the clipboard**, one line at a time.
- Cloud-init and guest tools from the ISO, both on Debian 13.
- A new Windows 11 VM with Secure Boot and a virtual TPM, up to the disk page of
  Windows setup.

**Paste the clipboard** on a Windows VM has not been tried. **Screenshot** has
not been tried on a real console yet, and **Copy** has not been tried on Wayland
or Windows. The other actions on this page are not confirmed on a real pool.
