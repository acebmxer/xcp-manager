# Connecting to a pool

## Connect

1. Click **Connect** (or **Connect to a server** on the first screen).
2. Type the server's name or IP address, the **Username** (`root` is filled in)
   and the **Password**. Any server of the pool will do.
3. Tick **Remember password** to keep it in your computer's keychain. The app
   then connects to this server each time it starts.
4. Click **Connect**.

The **▾** button beside the server box lists servers you used before.

To look around without a server, click **Try the demo server** on the first
screen.

To leave a pool, select it, open **Actions** and choose **Disconnect**. To
delete a saved password, open **Settings** and click **Forget** beside it.

## The certificate question

The app remembers each server's certificate the first time it connects. If it
later sees a different one, **Certificate Changed** appears and nothing is sent.

- You renewed the certificate or reinstalled the server: **Trust the New
  Certificate**.
- You did neither: **Don't Trust It**.

## View only

View only is on when you first start the app. **View only** shows at the top
right. You can browse and watch consoles, but nothing that changes a server or a
VM is sent, and consoles take no keys or clicks.

To make changes: **Settings**, then untick **Look, but change nothing**.

With View only off, connecting can change some things by itself: see
[View only](../README.md#view-only). The storage half of that has its own tick
in **Settings**: **Mount storage again when it's found unmounted**.

## The window

The window can't be made smaller than 1430 x 740, so nothing is cut off (the Console and Terminal buttons, the toolbar's names). On a screen too small for that, such as a
1366-pixel laptop screen, the smallest size is what the screen holds. A window saved
smaller by an earlier version opens at that size.

The app remembers the window's size and where it was, and opens there again (also when
it restarts itself after an update), on the monitor it was closed on. If that monitor is
no longer connected, the desktop chooses. This works on Windows, on X11 and on KDE with
Wayland; other Wayland desktops, GNOME for one, choose the place themselves.
Two monitors were tried on KDE with Wayland; X11 was tried with one screen; Windows has
not been tried.

## The design

**Settings**, **Appearance**, **Design** sets how the whole window looks; it changes at
once and is kept, and so is **Theme** (Light, Dark, System). There are four designs, each in light and dark:

- **Nebula** (the default): the buttons in a menu down the left side (icons only on a small
  screen), round cards, and rings for shares of a whole.
- **Ember**: square and compact, a strip along the top with the search, a row of
  buttons under it, lines between the areas, figures in the monospace font, a status line at the
  bottom, and blocks for shares of a whole.
- **Evergreen**: everything floats as rounded cards on the page, with a round bar of buttons under the top.
- **Original**: the look of earlier versions, the buttons across the top.

With **Nebula** chosen, a **Colors** row under Design offers **Default**, **Nord**, **Solarized**,
**Dracula** and **Monokai**. Only the colors change, at once, and each has a light and a dark
version that follow **Theme**. The choice is kept when another design is picked and Nebula is
chosen again. Solarized and Dracula (its light version is called Alucard) publish both; Nord and
Monokai publish a dark one only, so their light versions were made for this app from their colors.
Solarized's blue and green are a little lighter (dark) or darker (light) than the published ones,
so text in them is easy to read; the hue is the same, and its other colors are as published.

Every design has the same buttons and pages. Nebula, Ember and Evergreen draw the title
bar themselves: drag it to move the window, double-click it to maximize or restore, and drag an
edge or corner to resize. Original keeps the desktop's own title bar.

Where the app draws the title bar, there is no system window menu on a right-click, and
on Windows the drag-to-the-edge snapping is the system's only where it reaches a frameless
window.

With Original, the window's title bar follows the light or dark theme chosen in **Settings**, not the
desktop's.

On Linux, text selected in the app (in a text field, not in a password field and not in
the Terminal) is also put on the middle-click clipboard, so a middle-click pastes it in
another program.

## Tried on a real pool

Connecting with View only on, on XCP-ng 8.3, and saved passwords.
