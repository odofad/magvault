# Magvault

**An archive for camera cards.** Magvault copies a camera card, checks every byte, and keeps it: findable, backed up, and exactly as the camera wrote it. It runs in the terminal, on Ubuntu.

It is an archive tool, not an editor and not a media player. It never renames, changes or grades a file. It hands out whole cards, as they were ingested.

> **Status: in development (0.1.0).** It is used and tested on real cards, drives and ZFS pools, but there is no release and no package yet. File formats have version numbers; screens and commands may still change.

## What it does

A camera card that has been ingested is called a **mag**: one folder with every file of the card, a plain-text `magcard.txt`, and an [ASC MHL](https://github.com/ascmitc/mhl) inventory.

- **Verified ingest.** SHA-256 is computed when the card is first read. Every later copy, to a USB drive, the server or cold storage, is checked against it.
- **Field backups.** A client in the field copies cards to its own disk and to a pair of matched USB drives, without a connection. It sends them to the server when it is back.
- **Server and clients.** Clients reach the server over SSH with a key that can only talk to Magvault. The server checks each upload again before it takes it in.
- **Projects and names.** A mag belongs to one or more projects, and has a readable name in each. Its folder is never renamed.
- **320p proxies** of every clip, made on the graphics card (VAAPI) or the CPU.
- **Cold storage.** Zmags are removable ZFS pools of 2 to 12 drives. Mags are copied to them, evicted from the server, and pulled back when somebody needs them.
- **Logging and search.** Notes, tags, ratings and names for each clip, kept in the database and in the mag's own card.
- **Exports.** Whole mags, copied and checked, in a folder that can be shared over Samba.
- **Read access for other programs.** A program on the server, or on another machine with a key of its own, can read the archive and a catalogue of it. It can never change anything.
- **Snapshots, logs, health.** Nightly ZFS snapshots, one log file a day, and a health file for monitoring.

Every screen action also has a command.

## Principles

- **Everything is a file.** One SQLite database, folders of media, and plain text for the rest. When Magvault is down, `ls`, `rsync`, `cat` and `sqlite3` still work.
- **The files are the record.** The database is a fast index. A lost database can be rebuilt from the mags.
- **The original never changes.** File names, sidecar files and contents stay as the camera wrote them.
- **No accounts of its own.** Who you are is your Unix account or your SSH key. What needs root goes through one small helper, with a password each time.

More in [docs/design-philosophy.md](docs/design-philosophy.md).

## Build

Ubuntu 26.04 or newer, and Rust 1.89 or newer.

```sh
sudo apt install build-essential libsqlite3-dev rsync ffmpeg openssh-client
cargo build --release
sudo install -m 0755 target/release/magvault /usr/local/bin/magvault
sudo install -D -o root -g root -m 0755 target/release/magvault-helper /usr/lib/magvault/magvault-helper
```

A server for clients also needs `openssh-server`. Cold storage and snapshots need `zfsutils-linux`.

## Try it on one machine

```sh
sudo install -d -o "$USER" -g "$USER" /srv/magvault
export MAGVAULT_CONFIG=/srv/magvault/config
magvault --config "$MAGVAULT_CONFIG" init --root /srv/magvault     # folders, profiles, database
magvault serve                              # leave it running, in a terminal of its own
```

In another terminal:

```sh
export MAGVAULT_CONFIG=/srv/magvault/config
magvault projects create Demo --require-fps 25
magvault locations add Studio
magvault ingest /media/you/CARD --project Demo --location Studio

magvault mags                               # what is in the archive
magvault encoder                            # the proxies being made
magvault ui                                 # the terminal screens; F1 is help
```

`magvault --help` lists the commands, and `magvault help <command>` explains one.

## Documents

**Running a server**

- [The event folder](docs/sop/event-folder.md): where Magvault and other programs leave messages for each other
- [The client gate](docs/sop/client-gate.md): what a client's SSH key can reach
- [Snapshots](docs/sop/snapshots.md): the nightly snapshots, and getting a file back
- [Exports over Samba](docs/sop/samba-exports.md)

**In the field**

- [A field shoot](docs/sop/field-shoot.md): before, during and after

**Other programs**

- [How read access works](docs/app-access.md), and how to set it up [on the server](docs/sop/read-access.md) or [from another machine](docs/sop/reader-keys.md)
- [File formats](docs/formats.md): every file Magvault writes

**Words**: [the glossary](docs/glossary.md)

## The family

Magvault does one job. Other programs read what it publishes:

- [MagStudio](https://github.com/odofad/MagStudio): the rules and documents the programs share
- [MagPlay](https://github.com/odofad/MagPlay): a frame-accurate video player for the logging screen

## Development

This branch, `main`, holds the source of the program and the documents for the people who use it. The tests, the plan and the design documents are on the `dev` branch, where the work is done.

Comments in the code cite `PLAN.md` and decisions by number, such as D36. Those are in the development documents.

`cargo test` runs the unit tests in the source.

## License

Apache License 2.0; see [LICENSE](LICENSE). `magvault about` lists every library Magvault is built from, with its licence.

Copyright 2026 Painted Dog TV (Pty) Ltd
