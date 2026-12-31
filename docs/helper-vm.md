# The Helper VM

A small Linux VM in your pool that looks after it while the app is closed. It
sends alerts to your phone and feeds the **Advisor** page. What it does, how it
is kept safe, and what it sends to Anthropic when Claude is on are in its
[own page](../helper-vm/README.md).

## Set it up

Make the VM and follow [Install](../helper-vm/README.md#install).

**While only betas are out, the download commands there and in the app fail**
(they look for a full release). Instead, open the
[releases page](https://github.com/acebmxer/xcp-manager/releases), take
`svm-helper.tar.gz` and `svm-helper.tar.gz.sig` from the newest beta, copy both
into the VM, and carry on from the signature check.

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
While only betas are out, tick **Include beta versions** in **Settings** first.
The helper must already be 0.3.1 or newer for that. See
[Updating](../helper-vm/README.md#updating).

## Tried on a real pool

An earlier beta's setup was run. The current Claude sign-in, the app's Helper
and Advisor pages with this helper, and **Update it** are not confirmed.
