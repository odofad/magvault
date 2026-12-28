# SOP: the server's health (server admin)

**Who this is for:** the server's admin.

Status: written from the program. On a server the healthy state (`ok`) has been seen, and what a client says while serve is stopped (27 December 2026). The problem lines and their remedies have not been tried there.

## Every working day

1. Open Magvault on the server. The dashboard shows **Health** on the right.
2. `ok` means there is nothing to do.
3. Otherwise each problem says in plain words what is so, and under it what to do, with its key. Those about footage at risk stand first. The log (`v`) says more.

A monitoring program can read the same with `magvault status --check`.

## What each line means

The left column has the words of the health file, which `magvault status --check` and other programs show. The dashboard says the same in plain words.

### Footage at risk: act the same day

| Line | What to do |
|---|---|
| `integrity problem in mag …` | A file no longer matches what was read from the card. Magvault compares the mag and its copies by itself, which takes a while for a large mag. On the dashboard press `h`: the screen shows which copies are good, and Enter puts the good files back. When no good copy is here it names the zmag to dock, and mends the mag once that is docked. Delete nothing until then |
| `drive … failing` | Replace the drive with that serial number (`zmags.md`) |
| `server pool … …` | A drive of the server itself failed or is missing. Zmag manager (`z`), then `p`: the server's drives stand first. Replace the drive it names (`zmags.md`) |
| `zmag-NN pool …` (not `ONLINE`) | Zmag manager (`z`), then `p`. Replace the drive it names (`zmags.md`) |
| `copy of … on zmag-NN suspect` | Dock that zmag: the mag is copied there again by itself. If it is suspect again, look at the drives (`p`) |
| `copy of … to zmag-NN failed` | It is tried again every day, or at once with `c`. If it fails again, read the log |

### Protection that is missing

| Line | What to do |
|---|---|
| `mags without two zmag copies` (mags more than a week old) | Dock a primary and a backup zmag. The copies are made by themselves |
| `database not copied for 3 days` | Check that serve is running and the database disk has room. Read the log |
| `db snapshot too old` | No hourly snapshot of the database for a day. On the dashboard `f`, then `s` sets the snapshots up again |
| `… dataset shared over Samba` or `NFS` | Stop sharing it. Only exports may be shared (`samba-exports.md`) |

### Something is not working

| Line | What to do |
|---|---|
| `serve not running` | Press `o` on the dashboard and give your password. If it stops again, the screen shows its last words. Meanwhile clients say the server is not taking mags; theirs wait there safely and are sent when serve is back |
| `root … missing` | The server's drives are not open. Press `o`: it opens them, or says which are missing. When the settings are on them too, `magvault` asks to open them before it shows anything |
| `database not read: …` | Press `o` first: a folder may not be open. If the database is really damaged: `lost-database.md` |
| `encode of … failed` | Encoder (`t`): select the job, `Enter` tries it again. The footage is not affected |
| `inbox of … closed to serve` | A program closed its own folder (`read-access.md`) |
| `… not read` (pools, sharing, the list of damaged mags) | Magvault could not look, so it cannot say that all is well. Read the log |
| `catalogue not updating` | Other programs see old information. Read the log |

## Never

- Delete anything in a mag folder to make a problem go away.
- Ignore a `… not read` line: it is not the same as `ok`.
