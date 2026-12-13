# Magvault

Archive and retrieval system for camera media mags.

Strictly an archive tool, not an editor. It keeps raw camera mags organised, backed up, and findable, then hands people exactly the clips they ask for so they can cut in a real NLE.

Target: Ubuntu 26.04 and newer. Terminal-first (ratatui). Open source.

Built with Rust edition 2021; minimum Rust version **1.89** (`rust-version` in Cargo.toml: `File::lock` needs 1.89, and ratatui 0.30 needs 1.88).

## Design principles

- **Everything is a file.** SQLite database (one file), mag-dump directories, plain-text mag cards, export cards, profiles, logs. You can `ls`, `rsync`, `cat`, or query with `sqlite3` when the interface is down.
- **Terminal first.** All core modules are ratatui screens. Keyboard driven. A separate mouse-first desktop client is a later option.
- **Files are the long-term record.** The database is the fast index and is authoritative for metadata. The file manifest (names, sizes, SHA-256) is fixed at ingest. Logging fields are written back to the mag card so a lost database can be rebuilt.
- **Immutable raw media.** Original camera filenames and all sidecars are never renamed or altered.
- **Hash at ingest.** SHA-256 is computed when the card is first read. Every later copy (USB backup, server, zmag) is verified against those stored hashes.
- **rsync for all copies.** Progress comes from rsync. Verification happens after the copy.
- **Low resource.** 320p proxies for browsing. Originals stay cold until explicitly requested. Can boot straight into the tool.
- **The pool is the server.** On the server everything lives on ZFS, so moving the drives moves the system (from Phase 9).

## User model

No Magvault accounts. Access is the Unix user:

- **Server** runs as `magvault` (admin). Can open Profile Editor, Settings, Key module, Zmag manager.
- **Clients** share the username `magvaultclient`. Each client is identified by its own unique SSH key.
- Privileged operations go through one root-owned helper. Password required every time. No root login.

## What it does

- **Ingest** — Probe card, confirm metadata, verified copy, mag card + ASC MHL, queue 320p proxy. Card discovery and field backup sets in Phase 1.
- **Logging** — Per-clip notes, tags, rating, slow-motion, shot type, names. Written to the database and to the mag card.
- **Library** — Browse project → mag → clips. Build an export list (the export card). Works on server and client (client uses a local 320p proxy cache).
- **Export bins** — Named folders of original clips only. Read-only browser; edit jumps to Library.
- **Encoder** — Mostly automatic 320p queue. Manual jobs go to a fixed `custom_encode/` path.
- **Zmag manager** — ZFS cold storage of 2 to 12 drives in one parity group (mirror, raidz1, raidz2 or raidz3). Role (primary/backup) chosen at creation. Whole-mag rsync copies. Eject, snapshots, local pool health.
- **Profile Editor** — Admin-only. Camera (`.cam`) and encoder profiles.
- **Key module** — Admin-only. Generate or accept client SSH keys. Private key can be written to a file or USB and is not kept on the server.
- **Logs** — File-based, daily files, 30-day retention by default.
- **Settings** — Admin on server (path roots). Client sees only client-relevant paths.
- **Dashboard** — Landing screen. Server shows full status; client is thin and includes Library.

## Roadmap

**Phase 0 – Foundation** *(closed)*  
Config, schema, manual-path verified ingest (hash at ingest), mag card + ASC MHL, conflict handling. Tested on hardware. See `docs/tests/phase0-report.md`.

**Phase 1 – Client ingest & field backups** *(closed)*  
Card discovery (multiple readers/cameras). Field backup sets: matched master + slave, smaller-first prepare popup (ext4), Clean wipes mags but keeps the set. Reconnect-and-sync, pending-sync safety. Hardware tested. See `docs/phase1.md`.

**Phase 2 – Proxies, encoder, dashboards**  
320p queue, encoder module, server and client dashboards, telemetry.

**Phase 3 – Logging & Library**  
Logging module (with mag-card write-back), Library (server + client), export card, cold-pull requests.

**Phase 4 – Zmag manager**  
Create (with role), two-pane copy, auto-backup, eject, placements, local pool health.

**Phase 5 – Export bins, Profiles, Keys, Logs, Settings**  
Export bins browser, Profile Editor, Key module, Logs viewer, Settings.

**Phase 6 – Polish & optional desktop**  
Remote zmag stations, split, HQ toggle, separate mouse-first desktop client, packaging.

Each phase leaves a usable terminal system. Full detail is in PLAN.md.

## Status

**Phase 0 closed** (2026-11-26). Manual-path ingest and reconcile work on hardware. Report: `docs/tests/phase0-report.md`.

**Phase 1 closed.** Card discovery, client ingest, SSH gate, field backup sets, and the terminal UI all passed hardware review. See `docs/phase1.md`.

**Phase 2 paused.** Slices 1–4 implemented (temp projects, Project manager, Producer key + Job card, Encoder). Slices 5–6 are still open.

**Phase 3 in progress: Logging, first pass (server TUI).** Deployed and short-checked on hardware (`c65eaad`, report `docs/tests/logging-c65eaad-short-check-20261208.md`).
- `g` opens Logging: pick mag + clip, edit locked fields (description, tags, rating, slow motion, technical note, shot type, camera operator, director/producer).
- Autosave on field leave (request to serve); magcard rewritten on leaving clip/mag/screen (single backup); `v` revert + undo; `c` mark complete.
- The two visual issues from the check are fixed (`ae09308` Mags list scrolls, `dd9a60d` header says `producer`).
- Not yet: client view, playback, CLI command (gap G7).

**Phase 3: Library, first pass (server TUI).**
- `l` opens Library: Projects (open and closed) → Mags (warm / cold) → Clips → the export list (the export card) under a player placeholder; a status strip counts warm / cold / pulling.
- `a` adds a clip: the first asks for the export's name, then serve creates `bins/<name>/exportcard.txt`; every add rewrites the card, keeping one `.backup`. One project per export.
- `e` starts the export: serve asks the Zmag manager to pull each cold mag (a cold-pull request) and notes the start on the card.
- Not yet: the media copy into the bin, playback, editing an existing export, CLI command (gap G8).

**Phase 3: Library, first pass (client TUI).**
- `l` on the client dashboard opens the same four panes, read from the server through the gate (`library-projects`, `library-mags`, `library-clips`, `library-export`).
- Each clip shows its 320p proxy: `local` (in the proxy cache), `missing`, `pulling`, or `not made` (the server has none yet). The status strip counts them. `p` pulls the browsed mag's missing proxies (rsync through the gate, read-only).
- `a` / `e` send the export requests through the gate into this key's queue (numbered like every request); serve applies them, logged with the key's label, and the answer shows on the screen.
- Proxy cache: `proxy_cache` in the client's `path.conf` (default `client-proxies/` beside staging; a new client's `path.conf` has the line). Proxies are kept as `<proxy_cache>/db/<mag folder>/<clip path>.<ext>`.
- Server side: the gate needs the server config for these verbs. Put `--config <server config dir>` on the key's command line (`magvault --config /srv/mvtest/config gate --spool … --results … --client dit-a`); it is never looked up, and a key without it is refused the Library with a message naming the option. The gate's account (`magvaultclient`) must be able to read the database file (and its folder), `bins/` and `proxies/db/`. The other gate verbs need neither.
- Not yet: offline browsing and the offline export queue (described in `docs/mockups/library.md`), pulling finished exports, playback, CLI command (gap G8).

**Phase 5 piece: Export bins browser, first pass (server TUI).**
- `e` on the server dashboard: every export under `bins/` (name, project, created date, status), the selected export's card with each clip's status, and its folder on disk. Read-only.
- Status: a clip is done (copied), copying, cold (its mag is not online) or warm; an export is cold if any clip is, done when all are copied. Until the media copy exists, exports are warm or cold.
- `e` / `l` open the export in the Library for editing.
- Not yet: the client view, CLI command (gap G9).

**Phase 5 piece: Settings, first pass (server admin + client).**
- Server, `s` (admin only): the ten `path.conf` roots, each checked as it is typed (exists, will be created, error). Ctrl+S sends the changed roots to serve (`settings-save`), which checks again, writes `path.conf`, creates what is missing and logs it; blocked while any root has an error. Restart serve to use new roots; a save moves no data.
- Client, `s`: the proxy cache and the server host / user (a name only). Saved straight into the client's own `path.conf`, logged; used from the next start.
- `r` reloads; Esc and `r` ask "Discard changes?" when something is unsaved. `magvault.conf` has no settings yet.
- Not yet: CLI command (gap G10).

**Phase 5 piece: Logs viewer, first pass (server TUI).**
- `v` on the server dashboard: the day files `logs/YYYY-MM-DD.log`, newest first with a divider per file; the selected entry with its context lines. Read-only, never the database.
- `m` / `l` filter by module and level; `f` follow keeps the newest entry selected as lines arrive.
- `log_retention_days` (magvault.conf, default 30) is shown as a note. serve removes older day files when it starts and every 24 h while it runs (never today's), and logs one INFO line saying how many and the oldest date kept; a value that is not a whole number of days is refused with a WARN line and 30 is used.
- Not yet: the client view, CLI command (gap G11).

**Phase 2/5 piece: Key module, first pass (server TUI, admin).**
- `k` on the server dashboard: client keys by label and fingerprint. `g` generates an ed25519 pair (public key to serve; private key shown once, then `w` to a new file or `u` to a mounted USB drive as `magvault-client.key`; never kept on the server; Esc on the shown key, or leaving without writing, discards it and revokes its public key at once, so a key nobody holds never grants access). `p` adds a pasted public key with a label. `x` revokes after a confirm.
- Keys live in `<config>/client-keys.txt` (labels and public keys only), written by serve (`key-add` / `key-revoke`, admin only, logged). Nothing edits `authorized_keys`.
- The shown private key is for checking only (its lines are whole while it is shown); hand it over with `w` or `u`, as a key copied off the screen can lose or break characters.
- USB stick for `u`: mount it under `/media`, `/run/media` or `/mnt`, writable by `magvault`, with owner-only file modes, e.g. `sudo mount -o uid=magvault,gid=magvault,fmask=0177,dmask=0077 /dev/sdX1 /mnt/keystick` (the key file is then `-rw-------`; FAT gives every file the same mode, and `fmask=0077` would leave it `-rwx------`, still owner-only). FAT cannot store a mode per file: without an `fmask` the key file is readable by anyone, and the written note says "this drive cannot keep the key private (FAT): move it to the client and delete it from the stick" (also a WARN line, module `keys`).
- sshd setup (once, as root), so keys added here can log in:
  ```
  Match User magvaultclient
      AuthorizedKeysFile none
      AuthorizedKeysCommand /usr/local/bin/magvault --config /srv/mvtest/config authorized-keys %u
      AuthorizedKeysCommandUser magvault
  ```
  then `sudo sshd -t && sudo systemctl reload ssh`. Before switching, add every existing client's public key with `p` (the hand-written `authorized_keys` is no longer read for that user). sshd requires the command (`/usr/local/bin/magvault`) to be owned by root and not writable by group or others.
- Not yet: the producer flag in the module (still `producer_keys:` in magvault.conf), CLI command (gap G12).

**Phase 4: Zmag manager, first pass (server TUI, admin).**
- `z` on the server dashboard: online mags with how many zmags hold each (0 or 1 in amber) beside a tab per zmag (role, state, usage, its mags; a remote station's is status only), and an operations strip: auto-backup, the copy running with its progress, the queue, the open cold-pull requests.
- `c` copies the selected mag to the selected zmag: serve runs rsync of the whole mag directory into `<zmag>/mags/<folder>/`, then checks every file against its stored SHA-256; only then is the placement complete. `a` turns auto-backup on or off (`zmag_auto_backup` in magvault.conf): each mounted zmag receives the online mags with no copy on a zmag of its role yet.
- `s` snapshots (hold / release, destroy after a confirm), `p` pool health (state, drives, SMART; scrub, replace a drive, self-test), `n` a new zmag from four raw drives (raidz1, the fixed properties, the role chosen here, mounted at `/mnt/zmags/zmag-NN`).
- Pool and drive actions go through the root helper (`magvault-helper zmag-…`, zmags only) with the sudo password every time. Pools are created on the drives' `/dev/disk/by-id` paths (the screens show `sdX`). Sizes are what a zmag can hold (zfs used + available), not the raw pool size.
- Server setup (once, as root):
  - `apt install zfsutils-linux smartmontools`; install the helper as root:root 0755 in `/usr/lib/magvault/`.
  - `magvault` needs a password for sudo: a service account is created locked (`passwd -S magvault` shows `L`), and then every root action is refused. Set one with `sudo passwd magvault`.
  - sudoers: `Defaults:magvault timestamp_timeout=0`, and `magvault ALL=(root) /usr/lib/magvault/magvault-helper` unless a file in `/etc/sudoers.d/` already grants it (`sudo -l -U magvault`). Check with `visudo -c`.
- `x` ejects a zmag, `i` imports the zmags on attached drives (sudo password each time, no typed commands). `e` evicts a mag with copies on two zmags: it stays on the server as hot & cold in `b`, the recycle bin, until cleared there after a typed `yes` (or `u` puts it back online). serve pulls a cold mag back by itself when an export asks for it and a zmag holding it is docked (rsync, hash check, magcard rewritten).
- Not yet: remote stations, the media copy into export bins, the client view, CLI command (gap G13).

**Formats / consistency waves closed.**
- Wave 6 (version lines on formats) closed.
- Wave 6 / D2 (request sequence numbers) closed (`f5297f3` + `3d41034`). Requests carry `seq:`, serve applies by sequence. Wave 7 (e2e split, docs split, final pass) is open.

**Compliance rework** (to `docs/coding-rulebook.md`) completed through Wave 5 (`rework-w5`, 2026-12-08).

**Progress**
- Phase 0 and Phase 1 closed and hardware-verified.
- Phase 2 paused (slices 5–6 open).
- Phase 4 Zmag manager first pass is in and was checked on elever (`docs/tests/zmag-hardware-84f2786-20261209.md`); the fixes from that check and the recheck (by-id drive paths, usable size, multipath-safe drive list, mixed sizes, refusal messages) passed the retest (`docs/tests/zmag-retest-29634aa-20261210.md`). Eject / import, evict with the recycle bin, and cold pull are built and await their hardware check.
- Phase 3 Logging first pass is on the server and short-checked; the two visual fixes are in. Library's server and client first passes are in, not yet on hardware. The Export bins browser (server), Settings (server + client) and the Logs viewer (server) are in, not yet on hardware.
- Request format now versioned and sequenced.
- Compliance rework through Wave 5 complete.

Full plan and status: `docs/compliance-rework-plan.md`.

Decisions and the slice plan: `docs/phase2.md`.

All modules have locked behaviour in PLAN.md and mockups in `docs/mockups/`. Soft lock (warn before reusing a mag used on a production) is specified. Threat model and per-phase security gate are in PLAN.md.

## Documentation

- [PLAN.md](PLAN.md) — locked behaviour and rules for every module.
- [docs/architecture.md](docs/architecture.md) — the module map: layout, what each module does, how data flows, where config and state live.
- [docs/coding-rulebook.md](docs/coding-rulebook.md) — coding standards for maintainable, readable Rust.
- [docs/compliance-rework-plan.md](docs/compliance-rework-plan.md) — the rework to the rulebook (status at the top); `tests/run.sh fast|full` runs every check.
- [docs/formats.md](docs/formats.md) — every file format Magvault writes.
- [docs/tui-cli-parity.md](docs/tui-cli-parity.md) — every TUI action and its CLI command.
- Phase notes and reports live under `docs/`.

## License

Apache License 2.0

Copyright 2026 Painted Dog TV (Pty) Ltd

See [LICENSE](LICENSE) for the full text.
