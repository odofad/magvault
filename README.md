# Magvault

Archive and retrieval system for camera media mags.

Strictly an archive tool, not an editor and not a media library. It keeps raw camera mags verified, backed up and findable, logs the absolutes about them, and hands out whole mags as ingested. Finding and watching footage, clip lists and editors belong to sister projects that read what Magvault publishes.

Target: Ubuntu 26.04 and newer. Terminal-first (ratatui). Open source.

Built with Rust edition 2021; minimum Rust version **1.89** (`rust-version` in Cargo.toml: `File::lock` needs 1.89, and ratatui 0.30 needs 1.88).

## Design principles

- **Everything is a file.** SQLite database (one file), mag-dump directories, plain-text mag cards, export cards, profiles, logs. You can `ls`, `rsync`, `cat`, or query with `sqlite3` when the interface is down.
- **Terminal first.** All core modules are ratatui screens. Keyboard driven. A mouse-first desktop client would be a sister project beside Magvault.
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

What is built today. Phases 7–8b change Logging, the Library and exports (see the Roadmap below and PLAN.md "Decisions at a glance").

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

**Phase 2 – Proxies, encoder, dashboards** *(paused)*  
320p queue, encoder module, server and client dashboards. Slices 1–4 done; 5–6 open.

**Phase 3 – Logging & Library** *(first pass done)*  
Logging module (server TUI, mag-card write-back). Library (server + client TUI, export card, cold-pull requests). Media copy into bins and playback come in Phase 8.

**Phase 4 – Zmag manager** *(closed)*  
Create (2–12 drives, D33), two-pane copy, auto-backup, eject, placements, local pool health, import, forget, recycle, cold pull, drive replace. Closed 16 December 2026. See `docs/tests/zmag-*`.

**Phase 5 – Remaining modules** *(built; hardware test next)*  
Export bins browser, Key module, Logs viewer, Settings, Sudo helper, Event files, Profile Editor (camera and encoder profiles). Every screen has its command: `bins`, `logs`, `settings`, `zmags`, `keys`, `logging`, `mags`, `exports`, `profiles`. The Key module's USB export stays on the screen until Phase 10 removes it.

**Phase 6 – Polish**  
Split function, HQ proxy toggle. Packaging moves to Phase 9.

**Phase 7 – Projects, names, card version**  
Card version guard, many-to-many projects, Unassigned, mag numbers and names, 320p for every mag, magvault-magcard/2, Project manager right pane and z. Ingest gains the location, camera and kind in the folder name (D37, D40) and the people list (D39).

**Phase 8a – The plumbing**  
The event folder with inboxes and answers (D42), read access for other programs and their catalogue copy (D36), the basic Library with whole-mag exports by the admin (D35), Samba for the export drop folder only (D38).

**Phase 8 – Logging**  
Logging records the absolutes (D39): Type, Shot, People, Animals, Location, from server lists, with MagPlay as the player. The client dumps and logs, with a catalogue copy, a proxy cache and claims (D41). Imports, shared keys, soft lock.

**Phase 8b – Pictures**  
Photo mags (D30, D40): RAW + JPEG pairs as one photo, previews, photo fields with bursts, photos shown in the Logging screen. Tested on a real photo card.

**Phase 9 – ZFS on the server, packaging**  
Install screen, database dataset and restore mode, system-file copy, adopt, dashboard blocks, packaging and PPA. Profile updates. (The telemetry file was dropped on 18 December 2026; machine health is Vitalstatistix's.)

**Phase 10 – One system user per key**  
One system user per key (D32). Key module USB export removed. After security review of the design.

**Phase 12 – Remote stations**  
Remote zmag stations. (Moved from Phase 6 on 16 December 2026.)

**Sister projects** (moved out 18 December 2026)  
Built beside Magvault, not in it:
- Clients and Connections (deploy, hardening, WireGuard gateway);
- workbees, transcripts, species tagging;
- the Library (finding and watching footage, clip lists, editors);
- a mouse-first desktop client;
- MagPlay, the player (`odofad/MagPlay`);
- Vitalstatistix, machine health (`odofad/Vitalstatistix`);
- MagStudio, the family's shared rules, backups and menu (`odofad/MagStudio`).

They read what Magvault publishes and answer through import files. The list and their designs: `docs/project-scope-features.md` in `odofad/MagStudio`.

Each phase leaves a usable terminal system. Full detail is in PLAN.md.

## Status

**Phases 0–4 closed.** Phase 4 closed on 16 December 2026 after hardware tests, security review, and serval close-out. Findings fixed and pushed.

**Phase 5 built** (16 December 2026). Export bins, Key module, Logs, Settings, Sudo helper, event files and the Profile Editor are in, and every screen action has a command (no CLI gap left; `docs/tui-cli-parity.md`). Its hardware test on serval passed P00–P17 at `caa16e6` (`docs/tests/phase5-serval-caa16e6-20261219.md`); the rest, P18–P27b, runs in the retest on the newest build, which closes the phase. Its security review is done (`docs/tests/security-phase5-20261218.md`).

**Built since** (18 December 2026): the server dashboard moves with the arrow keys (D25), and the health file for monitors with `magvault status --check` (D34).

**Phases 7, 8a, 8, 8b, 9, 10 and 12 decided.** Phase 7 waits for the owner's go. Test stages (D43): serval and dora's VM now, elever (kept data) for alpha, serilla with a logging station for beta.

Full plan, decisions and current placement of remaining features: `PLAN.md`.

## Documentation

- [PLAN.md](PLAN.md) — locked behaviour and rules for every module.
- [docs/architecture.md](docs/architecture.md) — the module map: layout, what each module does, how data flows, where config and state live, and the Owners table (the one module that owns each thing, and the check that holds it).
- [docs/coding-rulebook.md](docs/coding-rulebook.md) — coding standards for maintainable, readable Rust.
- [docs/compliance-rework-plan.md](docs/compliance-rework-plan.md) — the rework to the rulebook (status at the top); `tests/run.sh fast|full` runs every check.
- [docs/formats.md](docs/formats.md) — every file format Magvault writes.
- [docs/tui-cli-parity.md](docs/tui-cli-parity.md) — every TUI action and its CLI command.
- [docs/README.md](docs/README.md) — the index of every other document: the SOPs, read access for other programs, test plans and reports, mockups.

## License

Apache License 2.0. `magvault about` (or `a` in any help in the TUI) shows the version and the commit, the licence, and every crate Magvault is built from with its licence (`share/third-party.txt`), and the tools it runs.

Copyright 2026 Painted Dog TV (Pty) Ltd

See [LICENSE](LICENSE) for the full text.
