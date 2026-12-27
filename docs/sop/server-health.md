# SOP: the server's health (server admin)

**Who this is for:** the server's admin.

Status: written from the program. On a server the healthy state (`ok`) has been seen, and what a client says while serve is stopped (27 December 2026). The problem lines and their remedies have not been tried there.

## Every working day

1. Open Magvault on the server. The dashboard shows **Health** on the right.
2. `ok` means there is nothing to do.
3. Otherwise each line is one problem. Find it below. The log (`v`) says more.

A monitoring program can read the same with `magvault status --check`.

## What each line means

### Footage at risk: act the same day

| Line | What to do |
|---|---|
| `integrity problem in mag …` | A file no longer matches what was read from the card. Magvault compares the mag and its copies by itself, which takes a while for a large mag. On the dashboard press `h`: the screen shows which copies are good, and Enter puts the good files back. When no good copy is here it names the zmag to dock, and mends the mag once that is docked. Delete nothing until then |
| `drive … failing` | Replace the drive with that serial number. On a zmag: `zmags.md` |
| `zmag-NN pool …` (not `ONLINE`) | Zmag manager (`z`), then `p`. Replace the drive it names (`zmags.md`) |
| `copy of … on zmag-NN suspect` | Dock that zmag and copy the mag there again (`c`). If it is suspect again, look at the drives (`p`) |
| `copy of … to zmag-NN failed` | Select the mag and the zmag and press `c`. If it fails again, read the log |

### Protection that is missing

| Line | What to do |
|---|---|
| `mags without two zmag copies` (mags more than a week old) | Dock a primary and a backup zmag. The copies are made by themselves |
| `database not copied for 3 days` | Check that serve is running and the database disk has room. Read the log |
| `… dataset shared over Samba` or `NFS` | Stop sharing it. Only exports may be shared (`samba-exports.md`) |

### Something is not working

| Line | What to do |
|---|---|
| `serve not running` | `sudo systemctl restart magvault-serve`. If it stops again, read `journalctl -u magvault-serve`. Meanwhile clients say the server is not taking mags; theirs wait there safely and are sent when serve is back |
| `root … missing` | A disk or dataset is not mounted. Mount it before you do anything else |
| `database not read: …` | First check that every disk is mounted. If the database is really damaged: `lost-database.md` |
| `encode of … failed` | Encoder (`t`): select the job, `Enter` tries it again. The footage is not affected |
| `inbox of … closed to serve` | A program closed its own folder (`read-access.md`) |
| `… not read` (pools, sharing, the list of damaged mags) | Magvault could not look, so it cannot say that all is well. Read the log |
| `catalogue not updating` | Other programs see old information. Read the log |

## Never

- Delete anything in a mag folder to make a problem go away.
- Ignore a `… not read` line: it is not the same as `ok`.
