# Updating servers and pools

Updates XCP-ng itself. (To update the app, see
[Installing and updating](installing.md#update).)

**Read this first:** installing has only been tried on a pool of one server with
no VMs. Try it on a test pool before one you rely on.

## Before you start

- Turn [View only](connecting.md#view-only) off. Looking at what's waiting works
  with it on.
- Pause your Xen Orchestra backup jobs: the app can't do that for you.
- Every server must be on to update the whole pool.

## See what's waiting

Click **Updates** at the top. The app asks each server's own updater. Each server
lists its packages, their version, size
and newest change note. **Read again** asks again. The list doesn't say which
updates are security fixes.

## Update one server

Click **Update** beside it, read what will happen and confirm. The server goes
into maintenance mode (its VMs move to the other servers), installs, restarts,
comes out of maintenance mode and takes its VMs back.

The pool's coordinator goes first. Until it is up to date, the other servers'
buttons stay off and say why.

## Update the whole pool

Click **Update the pool** and confirm. Servers are updated one at a time, the
coordinator first. It stops at the first failure and says which are done.

- **Eject these ISOs first** (ticked): an ISO in a VM's drive can stop it moving.
- **High availability** is turned off for the update and on again after. If it
  can't be turned on again, the app says so.

## When a VM can't move

Nothing is shut down without asking. **Some VMs can't move** lists each one and
why. Choose to shut it down (it's started again after), or, if its disks are on
that server, to move it with its disks. Then **Go on with the update** or
**Cancel the update**.

## Schedule it

Click **Schedule update…**, pick a day and time, then **Schedule update**. The app
must be open and connected at that time, on a computer that is awake (there is an
option to keep it awake). It can be changed or cancelled in the same window.

## If it stops half way

A server may be left in maintenance mode with its VMs elsewhere. Read the steps
in the window, then select the server and choose **Actions**, **Exit Maintenance
Mode…**. You can also use **Maintenance Mode…** there on its own.

## Beta updates

**Include beta updates** offers packages XCP-ng is still testing. It asks you to
accept a warning, and is off again the next time you open the window. **Test
systems only:** there is no easy way back. They are installed over SSH as root,
so your computer needs `ssh` (on Windows, the OpenSSH Client feature). SSH is
switched on for this if it's off, and off again after.

## A new major version

Select the pool, then **Actions**, **Rolling Pool Upgrade…**. This reinstalls
each server with the new version. It is not the same as updating.

## Tried on a real pool

**Update the pool** ran from start to finish on a spare pool of one server with
no VMs: it installed 104 updates, restarted the server, and turned maintenance
mode on and off by itself.

**Not tried on a real pool:** moving VMs during an update, more than one server,
a failed update, beta updates, a scheduled update and Rolling Pool Upgrade.
