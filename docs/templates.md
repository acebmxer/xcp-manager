# Make a template

A template is a shut-down VM that new VMs are made from.

## 1. Generalize the VM

Without this, every VM made from the template has the same identity. Run the
script for its system **inside the VM**. It shuts the VM down. Don't start it
again before the next step.

The command is shown, with **Copy**, on the **Templates** page and in **Make
Template**. What the scripts do is in
[Generalize a VM](../generalize/README.md).

## 2. Make the template

1. Turn [View only](connecting.md#view-only) off.
2. With the VM off, select it and choose **Actions**, **Make Template…**. Or click
   **Templates** at the top, then **New Template**, and pick the VM.
3. Fill in the name and description.
4. Choose **A copy of the VM, which stays as it is**, or **Turn the VM itself into
   the template** (the VM is then gone from the list).
5. Click **Make Template**.

You can also make one from a [snapshot](snapshots.md#use-one).

## 3. Use it

Click **Templates** at the top. Each template has buttons to make a **New VM**
from it, copy, export or delete it. Deleting a template deletes its disks; VMs
already made from it aren't touched.

## Tried on a real pool

Guest tools from the ISO, on Debian 13. The Windows generalize script has not
been tried. The Linux script and making a template are not confirmed on a real
pool.
