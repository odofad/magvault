# SOP: the nightly snapshots of mags and proxies (server admin)

**Who this is for:** the server's admin (PLAN.md D36, `docs/app-access.md` §9).

Status: 23 December 2026. Not run on real ZFS yet.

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

On the command line: `magvault snapshots`, then `magvault snapshots clear --older-than 3` (or `--all`).

What is freed cannot be brought back: a file deleted by mistake last week is gone then. The database's snapshots, those made by hand and held ones are never touched.

## Get a file back

The snapshots are under the folder itself, read-only:

```sh
ls /srv/magvault/mags/.zfs/snapshot/
```

Copy a mag folder out of one with the admin's account, then run `magvault reconcile <the mag> --verify-hashes`.

## When the row is amber

- `no daily snapshots are taken yet`: set them up.
- `the newest is from … ago: the nightly timer does not run`: `systemctl status magvault-snapshots.timer magvault-snapshots.service`; then set them up again.
- `… has N% left`: free snapshot space, or clear mags that have their zmag copies.

## Stop them

`sudo systemctl disable --now magvault-snapshots.timer`. The snapshots that are there stay until they are freed.
