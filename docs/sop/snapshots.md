# SOP: the nightly snapshots of mags and proxies (server admin)

**Who this is for:** the server's admin (PLAN.md D36, `docs/app-access.md` §9).

Status: 23 December 2026. Tested on serval (6c5fe20). The way to get a file back was rewritten after that test.

## What they are

Every night at 02:40 the server takes a ZFS snapshot of the mags and of the proxies and keeps the 7 newest. A mag or proxy deleted or changed by mistake can be copied back from one. They are not a backup: they are on the same drives.

A mag that is cleared from the server stays in the snapshots, so its space comes back up to 7 nights later.

## Set them up (once)

1. `mags` and `proxies` must each be a ZFS dataset of their own.
2. Dashboard, `f`, then `s`. Type the sudo password. (Or `magvault snapshots setup`.)
3. The first snapshots are taken at once, and the row on the Dashboard shows them.

Do it again after `mags` or `proxies` moves to another dataset. It takes no extra snapshot when last night's is there.

It writes `/etc/magvault/snapshots.conf` and the units `magvault-snapshots.service` and `magvault-snapshots.timer`. Root's helper reads the datasets only from that file.

## Free their space

1. Dashboard, `f`. Each choice shows what it frees: older than 3 days, older than 1 day, all.
2. Select one, Enter, `y`, the sudo password.

The numbers are what the snapshots hold. The pool gets about a tenth less back (serval: 489 MB of 540 MB). "Can be freed" leaves out what snapshots made by hand, and held ones, hold on to.

On the command line: `magvault snapshots`, then `magvault snapshots clear --older-than 3` (or `--all`).

What is freed cannot be brought back: a file deleted by mistake last week is gone then. The database's snapshots, those made by hand and held ones are never touched.

## Get a mag or a file back

The snapshots are under the folder itself, read-only. Work as `magvault` (`sudo -u magvault -i`), so that serve can use what comes back.

1. **Choose the snapshot.** `ls /srv/magvault/mags/.zfs/snapshot/`. Take the newest one from after the mag was committed and before the mistake. The names are in UTC.

2. **A whole mag:** copy the folder, then check it.

   ```sh
   cd /srv/magvault/mags
   cp -a .zfs/snapshot/<snapshot>/<mag folder> .
   magvault reconcile <mag folder> --verify-hashes
   ```

   Its files belong to `magvault` now, not to the upload account, and the folders inside lose their set-group bit. Both are fine: only serve writes there.

3. **One file:** remove the damaged one first. Written over, it keeps its old owner, and `cp` cannot give it its time back.

   ```sh
   cd /srv/magvault/mags/<mag folder>
   rm <file>
   cp -p ../.zfs/snapshot/<snapshot>/<mag folder>/<file> <file>
   magvault reconcile <mag folder> --verify-hashes
   ```

   The file belongs to `magvault` now, and its neighbours to the upload account. That is fine too.

4. **A proxy** needs no snapshot: `magvault reconcile <mag folder>` finds that it is gone, and the encoder makes it again.

5. `--verify-hashes` with nothing wrong also clears the mag's problem in the health file, within two minutes. serve needs no restart.

6. **An export that failed meanwhile** is not tried again by itself: add the mag to it again (Library, `e`).

## When the row is amber

- `no daily snapshots are taken yet`: set them up.
- `the last nightly run was …`: the timer does not run. `systemctl status magvault-snapshots.timer`, then set them up again.
- `the last nightly run failed`: `systemctl status magvault-snapshots.service` says why.
- `… has N% left`: free snapshot space, or clear mags that have their zmag copies.

## Stop them

`sudo systemctl disable --now magvault-snapshots.timer`. The snapshots that are there stay until they are freed.
