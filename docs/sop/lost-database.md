# SOP: a lost or damaged database (server admin)

**Who this is for:** the server's admin (`docs/app-access.md` §9).

Status: a missing and a damaged database were both brought back on a test machine, 28 December 2026; not yet on a real server.

The mags are safe without the database: each one carries its own mag card. This brings the
database back.

## When

Magvault on the server opens on **The database is lost**, or **The database is damaged**, in place of the dashboard.

## Steps

1. **Is every drive connected?** If the screen says that a drive may not be connected, connect it and press `r`. A database that is only out of reach is not lost.
2. **Connect the zmags** you have at hand. They hold copies of the database too, and the mags that are no longer on the server.
3. Read which copy it found, and from when. Press `Enter` and give your password.
4. **Wait** while three steps tick: the database is brought back, the server is started, and every mag is compared with its card.
5. A mag that could not be read is named, with the reason. `Enter` opens the dashboard.

**If a step did not work,** the reason stands under it. `Enter` tries again from there.

**If the dashboard opens and the health line says the database cannot be read,** or to use a copy you kept yourself, do it by hand:

1. `sudo systemctl stop magvault-serve`, then `sudo -u magvault -i`
2. `magvault database` lists the copies. `magvault database restore --from <file>` takes yours. Every mag card then wins over it, because its name does not say how old it is.
3. `exit`, then `sudo systemctl start magvault-serve`

## What comes back

| | With a copy | From the mag cards alone |
|---|---|---|
| Mags, clips, files and their hashes | yes | yes |
| Projects and mag numbers | yes | yes |
| Logging and notes | yes | yes |
| Which zmag has which mag | yes | yes, from the mounted zmags |
| Requirements of projects that do not wait for an answer, closed projects | yes, as in the copy | no |
| Exports, encoder jobs | yes, as in the copy | no |
| Who set each field, and when | yes, as in the copy | no: "restore" |
| "Logging complete" marks | yes, as in the copy | no |

A copy is at most a day old, and the mag cards fill in the rest of that day. The database
that was there is set aside in the same folder (`magvault-…-before-restore.sqlite`). Delete
it by hand when all is well.
