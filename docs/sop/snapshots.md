# SOP: the nightly snapshots of mags and proxies (server admin)

**Who this is for:** the server's admin (`docs/app-access.md` §9).

Status: tested on hardware, 23 December 2026.

## What they are

Every night at 02:40 the server takes a ZFS snapshot of the mags and of the proxies and keeps the 7 newest. A mag or proxy deleted or changed by mistake can be copied back from one. They are not a backup: they are on the same drives.

A mag that is cleared from the server stays in the snapshots, so its space comes back up to 7 nights later.

## The database's own

On a server made by Magvault's setup the database is a dataset of its own. It gets a snapshot every hour; 48 hours of them stay, then one a day for 30 days. `Free their space` never touches these: they are the way back to an hour ago. The units are `magvault-db-snapshots.service` and `magvault-db-snapshots.timer`.

## Set them up (once)

The setup of a new server does this. On a server set up by hand:

1. `mags` and `proxies` must each be a ZFS dataset of their own.
2. Dashboard, `f`, then `s`. Type your password. (Or `magvault snapshots setup`.)
3. The first snapshots are taken at once, and the row on the Dashboard shows them.

Do it again after `mags` or `proxies` moves to another dataset. It takes no extra snapshot when last night's is there.

It writes `/etc/magvault/snapshots.conf` and the units `magvault-snapshots.service` and `magvault-snapshots.timer`. Root's helper reads the datasets only from that file.

## Free their space

1. Dashboard, `f`. Each choice shows what it frees: older than 3 days, older than 1 day, all.
2. Select one, Enter, Enter again, your password.

The numbers are what the snapshots hold. The pool gets about a tenth less back (489 MB of 540 MB in a test). "Can be freed" leaves out what snapshots made by hand, and held ones, hold on to.

On the command line: `magvault snapshots`, then `magvault snapshots clear --older-than 3` (or `--all`).

What is freed cannot be brought back: a file deleted by mistake last week is gone then. The database's snapshots, those made by hand and held ones are never touched.

## Get a mag or a file back

A file or a whole mag that was deleted or changed is put back by Magvault itself. Nothing is copied by hand.

1. **Have the mag looked at**, when the dashboard does not name it yet. Work as `magvault` (`sudo -u magvault -i`):

   ```sh
   magvault reconcile <mag folder> --verify-hashes
   ```

   Within a minute the dashboard has a line for it, and Magvault compares its files with the snapshots and with every zmag that is docked. For a large mag that takes a while.

2. **Press `h` on the dashboard.** The screen shows the damaged and missing files, and which copies are good. The cursor is on the best one.

3. **Press Enter, then Enter again.** Only the damaged files are put back, and the whole mag is checked. When no good copy is here, the screen names the zmag to dock; the files are put back by themselves once it is docked. When the screen says that the files match the card and only the server's record is wrong, dock a zmag with the mag: Enter then puts the record right.

On the command line: `magvault damaged`, then `magvault damaged show <mag>` and `magvault damaged mend <mag>`.

4. **A proxy** needs no snapshot: `magvault reconcile <mag folder>` finds that it is gone, and the encoder makes it again.

5. **An export that failed meanwhile** is not tried again by itself: add the mag to it again (Library, `e`).

## When the row is amber

- `no daily snapshots are taken yet`: set them up.
- `the last nightly run was …`: the timer does not run. `systemctl status magvault-snapshots.timer`, then set them up again.
- `the last nightly run failed`: `systemctl status magvault-snapshots.service` says why.
- `… has N% left`: free snapshot space, or clear mags that have their zmag copies.

## Stop them

`sudo systemctl disable --now magvault-snapshots.timer`. The snapshots that are there stay until they are freed.
