# The Helper VM

A small Linux VM in your pool that looks after it while the app is closed. It
sends alerts to your phone and feeds the **Advisor** page. What it does, how it
is kept safe, and what it sends to Anthropic when Claude is on are in its
[own page](../helper-vm/README.md).

## Set it up

Make the VM and follow [Install](../helper-vm/README.md#install).

The download commands there and in the app fetch the newest full release.

## Use it from the app

Select the pool and open the **Helper** tab. Turn
[View only](connecting.md#view-only) off to change anything.

- **Where alerts go:** turn a channel on, fill it in, click **Save**, then
  **Send a test alert**.
- **Which ones, and when:** how serious, and quiet hours.
- **What it watches** and **What it does by itself:** storage limit, missed
  snapshot schedules, mounting shared storage, starting VMs in order.

Changes take effect after **Save**; **Undo changes** drops them.

The **Advisor** button at the top lists what the Helper VM found. **Check now**
asks for a fresh look, and **Dismiss** takes an item off the list.

## Update it

When a newer helper comes with the app, the **Helper** tab offers **Update it**.
The helper must already be 0.2.0 or newer for that (0.3.1 or newer to take a beta).
When it is done, a note says so on the **Helper** tab and the **Advisor** page; close it
with its x, or it goes by itself when you leave those two pages. The note of an update that
didn't work stays until you close it with the x.
See
[Updating](../helper-vm/README.md#updating).

## Stop, Reinstall, Unregister

Under **Controls** on the **Helper** tab. Each asks first, and none works in View only.
They need Helper VM 0.4.0: an older one says so, and **Update it** brings the new one.

- **Stop**: the VM keeps running, but its checks, alerts and starting of VMs in order wait.
  The button becomes **Start**.
- **Reinstall**: the helper installs itself again from GitHub (the release is checked against the
  release key as for Update it), keeping its settings. If it doesn't answer, the page shows the two
  commands to run in its Terminal, and **Open its Terminal** goes there.
- **Unregister**: the helper turns itself off, then the app clears everything it left in the pool:
  its alert settings (and the secret holding the channels' tokens), notes, the Advisor's list. VMs it
  started in order start with their server by themselves again. The VM stays, unless you tick
  **Delete the VM too**; that deletes its disks too and is offered only when the app is certain which
  VM the helper runs in. A helper that no longer answers is cleared at once; if its VM runs again,
  it puts itself back.

## Tried on a real pool

An earlier beta's setup was run, and **Update it** took a real helper from 0.2.0
to 0.3.1. The current Claude sign-in and the app's Helper and Advisor pages with
this helper are not confirmed.
