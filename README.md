# Magvault

**An archive for camera cards.** Magvault copies a camera card, checks every byte, and keeps it: findable, backed up, and exactly as the camera wrote it. It runs in the terminal on Ubuntu, on a server and on the laptops that go into the field.

It is not an editor or a media player. It never renames or changes a camera file, and it hands out whole cards, as they were ingested.

> **Status: in development, version 0.1.0.** Magvault is tested on real camera cards, drives and ZFS pools. There is no release or package yet: you build it from source. Screens and commands may still change.

## How it works

1. **Ingest a card.** Magvault copies it and computes a SHA-256 for every file as it is first read.
2. **The card becomes a mag:** a folder with everything that was on the card, a plain-text `magcard.txt`, and an [ASC MHL](https://github.com/ascmitc/mhl) inventory.
3. **The mag is kept safe.** Every later copy, to a USB drive, the server or cold storage, is checked against those first hashes.
4. **You find it and hand it out.** Magvault makes a small proxy of every clip, keeps notes about the clips, and exports whole mags.

On disk a mag looks like this:

```
mags/20261224_Studio_A7SIII_video_<uuid>/
    DCIM/100CANON/MVI_0001.MP4      the camera's files, untouched
    ascmhl/                         the ASC MHL inventory
    magcard.txt                     what it is, every file and its hash, the notes
```

People see a readable name for it, such as `2026_12_24_Demo_A7SIII_Mag01`.

## What works today

| | |
|---|---|
| **Field backups** | A client copies cards to its own disk and to a pair of matched USB drives without a connection, and sends them to the server later |
| **Server and clients** | Clients connect over SSH with a key that can only talk to Magvault. The server checks each upload again before it takes it in |
| **Projects** | A mag can be in more than one project, and has a name of its own in each |
| **Proxies** | A 320p proxy of every clip, encoded on the graphics card (VAAPI) or the CPU, at the source's frame rate and with every audio channel kept |
| **Cold storage** | Removable ZFS pools of 2 to 12 drives, called zmags. Mags are copied there, cleared from the server, and brought back when they are needed |
| **Logging and search** | Notes, tags, ratings and names for each clip, kept in the database and in the mag's own card |
| **Exports** | Whole mags, copied and checked, in a folder you can share over Samba |
| **Other programs** | Programs on the server, or on another machine with their own key, can read the archive and its catalogue, but never change it |
| **Looking after it** | Daily ZFS snapshots, one log file a day, and a health file for monitoring |

What you do on the screens can also be done with commands.

**Camera profiles included:** Sony A7 III, A7S III, FX6, FS5, FS7, FDR-AX33, FDR-AX53 and NEX-VG20, Panasonic AG-CX350, and generic AVCHD. A profile is a small text file, so you can add your own.

**New, still being tested:** a new logging screen, with video playback beside it, and photos: RAW and JPEG pairs, bursts, previews and logging.

**Built, not yet released:** setting up a server on a screen, Ubuntu packages, and an account for each person.

## Principles

- **The original never changes.** File names, sidecar files and contents stay as the camera wrote them.
- **Everything is a file.** One SQLite database, folders of media, and plain text for the rest. When Magvault is down, `ls`, `rsync`, `cat` and `sqlite3` still work.
- **The mags are the lasting record.** Each one carries its own details, hashes and notes, so the archive can be understood without the database. Back up the database all the same.
- **No accounts of its own.** Who you are is your Unix account or your SSH key. What needs root goes through one small helper, which asks for a password every time.

More in [the design philosophy](docs/design-philosophy.md).

## Build and install

You need Ubuntu 26.04 or newer, and Rust 1.89 or newer.

```sh
sudo apt install build-essential libsqlite3-dev rsync ffmpeg libimage-exiftool-perl openssh-client
cargo build --release
sudo install -m 0755 target/release/magvault /usr/local/bin/magvault
sudo install -D -o root -g root -m 0755 target/release/magvault-helper /usr/lib/magvault/magvault-helper
```

A server that takes in clients also needs `openssh-server`. Cold storage and snapshots need `zfsutils-linux`.

## Try it on one machine

Make an archive and start the server part. Leave it running in its own terminal:

```sh
sudo install -d -o "$USER" -g "$USER" /srv/magvault
magvault --config /srv/magvault/config init --root /srv/magvault --write-pointer
magvault serve
```

In a second terminal, make a project and a location, then ingest a card. Use your own card's path and frame rate:

```sh
magvault projects create Demo --require-fps 25
magvault locations add Studio
magvault ingest /media/you/CARD --project Demo --location Studio
```

Then look at what you have:

```sh
magvault mags          # the mags in the archive
magvault encoder       # the proxies being made
magvault ui            # the screens; F1 is help
```

`magvault --help` lists every command, and `magvault help <command>` explains one.

## Documents

| For | Read |
|---|---|
| **Everyone** | [Operating manual](docs/sop/manual.md) · [Troubleshooting](docs/sop/troubleshooting.md) |
| **A shoot** | [Set up a computer](docs/sop/set-up-a-client.md) · [A field shoot](docs/sop/field-shoot.md): before, during and after |
| **Running a server** | [Set up the server](docs/sop/set-up-a-server.md) · [Who has access](docs/sop/accounts.md) · [Server health](docs/sop/server-health.md) · [Zmags](docs/sop/zmags.md) · [Snapshots](docs/sop/snapshots.md) · [A lost database](docs/sop/lost-database.md) · [Exports over Samba](docs/sop/samba-exports.md) · [What a client's key can reach](docs/sop/client-gate.md) · [The event folder](docs/sop/event-folder.md) |
| **Connecting a program** | [How read access works](docs/app-access.md) · [Set it up on the server](docs/sop/read-access.md) · [Set it up from another machine](docs/sop/reader-keys.md) · [File formats](docs/formats.md) |
| **The words used** | [Glossary](docs/glossary.md) |

## Related projects

- [MagPlay](https://github.com/odofad/MagPlay): a light, frame-accurate video player for proxies. The logging screen on a client plays the proxies in it. Logging works without it too.
- [MagStudio](https://github.com/odofad/MagStudio): the documents and rules that Magvault and its sister projects share.

## Development

The `main` branch is for people who use Magvault: the source and the documents above. The `dev` branch also has the tests, the plan and the design documents. Comments in the code that cite `PLAN.md` or a decision number refer to those.

`cargo test` runs the tests. On `dev`, read `CLAUDE.md` and `docs/coding-rulebook.md` before changing anything.

## License

Apache License 2.0; see [LICENSE](LICENSE). `magvault about` lists the libraries Magvault is built from, with their licences.

Copyright 2026 Painted Dog TV (Pty) Ltd
