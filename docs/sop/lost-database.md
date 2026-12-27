# SOP: a lost or damaged database (server admin)

**Who this is for:** the server's admin (`docs/app-access.md` §9).

Status: tested in the test suite, 26 December 2026; not yet on a server.

The mags are safe without the database: each one carries its own mag card. This brings the
database back.

## When

- `magvault serve` says `no database at …` and the disk it was on is really gone, or
- it says `database disk image is malformed`, or
- the health file says `database not read`.

First check that every disk is mounted. A database that is only not mounted is not lost.

## Steps

1. Stop serve: `sudo systemctl stop magvault-serve`
   Then work as serve's account: `sudo -u magvault -i`.
2. See what copies there are: `magvault database`
3. Bring it back: `magvault database restore`
   A copy you kept under another name: add `--from <file>`. Every mag card then wins over it,
   because its name does not say how old it is.
4. Read what it says. A mag it could not restore is named, with the reason.
5. Back on your own account, start serve: `sudo systemctl start magvault-serve`
6. As `magvault` again, compare every mag with its card: `magvault reconcile --all`

The zmags should be mounted: they hold copies of the database too, and the mags that are no
longer on the server.

## What comes back

| | With a copy | From the mag cards alone |
|---|---|---|
| Mags, clips, files and their hashes | yes | yes |
| Projects and mag numbers | yes | yes |
| Logging and notes | yes | yes |
| Which zmag has which mag | yes | yes, from the mounted zmags |
| Requirements of real projects, closed projects | yes, as in the copy | no |
| Exports, encoder jobs | yes, as in the copy | no |
| Who set each field, and when | yes, as in the copy | no: "restore" |
| "Logging complete" marks | yes, as in the copy | no |

A copy is at most a day old, and the mag cards fill in the rest of that day. The database
that was there is set aside in the same folder (`magvault-…-before-restore.sqlite`). Delete
it by hand when all is well.
