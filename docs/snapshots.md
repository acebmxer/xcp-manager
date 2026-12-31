# Snapshots and schedules

A snapshot keeps a VM's disks (and, if you like, its memory) as they are now, so
you can go back. Turn [View only](connecting.md#view-only) off first.

A VM that has a server's [whole disk](whole-disks.md) can't have snapshots.

## Take one

1. Select the VM and open its **Snapshots** tab.
2. Click **New Snapshot…** (or **Take Snapshot…** if it has none).
3. Change the name if you like. Tick **Include its memory** to resume exactly
   where you were; the VM pauses while its memory is written.
4. Click **Take Snapshot**.

## Use one

Tick a snapshot in the list, then:

- **Revert…** puts the VM back. What changed since is lost, unless you tick
  **Take a snapshot of now first, to be able to come back**.
- **New VM…** and **Make Template…** work on snapshots without memory.
- **Export to a File…** and **Delete…** also work on several at once.

Delete old snapshots: they slow the VM's disks a little and hold space.

The **Snapshots** button at the top lists every VM's snapshots. Tick several VMs
there to snapshot them or put them on a schedule at once.

## Schedules

A schedule takes snapshots by itself and keeps the last few, deleting the
oldest it took.

1. Click **Snapshots** at the top, open the **Schedules** tab and click **New
   Schedule**.
2. Fill in **Name**, **Every** (**Hour**, **Day** or **Week**), the time,
   **Keep** (how many per VM) and **Holds** (**Disks** or **Disks and memory**).
3. Tick its VMs and click **Save**.

You can also click **Schedule…** on a VM's **Snapshots** tab.

- A VM is on one schedule at most.
- A missed time is skipped. A [Helper VM](helper-vm.md) can make it up.
- A paused schedule takes nothing, not even when you run it by hand.

## Tried on a real pool

An hourly schedule took its snapshot by itself. Reverting and the other buttons
are not confirmed on a real pool.
