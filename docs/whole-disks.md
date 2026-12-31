# Give a VM a whole disk

This hands one of a server's physical disks to one VM, as a NAS wants its disks.

**The VM can erase the disk.** While it has it, the VM stays on that server and
can't be moved to another, snapshotted, copied or exported.

## Add it

1. Turn [View only](connecting.md#view-only) off.
2. Select the VM. On **Overview**, click **Add disk**, then **Whole disk**.
3. The first time, click **Look for its disks…**.
4. If SSH is off on the server, choose **Switch SSH on** (it is switched off
   again after), or **Use its console**: log in as root there and click **Type
   the Command**.
5. Pick a free disk. Disks in use can't be picked. Check what the app says is
   already on it.
6. Click **Give Disk**.

Looking changes nothing on the disks. **Look for its disks again…** finds a disk
you added to the server.

A VM without guest tools that is running may only see the disk after its next
start.

## Take it off

On **Overview**, open the disk and click **Take it off this VM…**. Nothing on
the disk is deleted. If the VM is running, stop using the disk inside it first,
or data being written can be lost. Deleting the VM also leaves the disk alone.

## Tried on a real pool

Finding a server's disks with SSH off: the app switched SSH on, then off again.
No disk was added to a VM, so adding one and taking it off have not been tried.
