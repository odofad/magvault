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
- **Zmag manager** — 4-drive RAIDZ1 cold storage. Role (primary/backup) chosen at creation. Whole-mag rsync copies. Eject, snapshots, local pool health.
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

**Phase 2 paused.** Slices 1–4 implemented (temp projects, Project manager, Producer key + Job card, Encoder). Feature work is paused for the compliance rework.

**Compliance rework** (to `docs/coding-rulebook.md`)
- Wave 0 (safety net) done on 2026-12-03 (`c50ae09`). Formatting, clippy, compliance ratchet, behaviour-recording contract, inventories.
- Wave 1 (foundations) done on 2026-12-03 (`eb51722`, tag `rework-w1`). `lib.rs`, `ErrorKind`, `sys.rs`, `Cmd`, db helpers, typed vocabulary, shared widgets, `shared/rules.rs`.
- Wave 2 (defects) done on 2026-12-03 (`6a4483a`, tag `rework-w2`). D1–D6, E1–E3, A–J and retest fixes. Compliance counts improved; hardware retests passed.
- Wave 3 (data layer) done on 2026-12-03 (`f43edaf`, tag `rework-w3`). Every table owned by its store; §14/§15 compliance counts at 0. Hardware retest passed (`63ef276`).
- Wave 4 (unit tests on the data path) done on 2026-12-04 (`ce87113`, tag `rework-w4`). Unit and integration tests (`tests/*.rs`); 155 → 261 tests; modules without unit tests 12 → 5 (TUI and helper).
- Wave 5 (structure cleanup) in progress (to `12c3057`):
  - Step 7 (`client/` split) done (`7a5d55e`)
  - Step 8 (`ingest/` split) done (`aebc0b4`)
  - Step 8b (Ui interface) done (`17225e0`)
  - Hardware retest (7+8+8b) passed, no behaviour change (`18b5a26`)
  - Step 9 (`tui/client/` split) done (`5df6f49`)
  - Piece 1 (ErrorKind) done (`12c3057`): `unwrap_calls` 33 → 0, `errors_matched_by_text` 6 → 2, `rework_markers` 34 → 9
  - Remaining: move external calls into `cmd.rs`, `gate::reply`, Q4 globals, G1–G6 CLI commands, end-of-wave entry + `rework-w5` tag

Full plan and status: `docs/compliance-rework-plan.md`.

Decisions and the slice plan: `docs/phase2.md`.

All modules have locked behaviour in PLAN.md and mockups in `docs/mockups/`. Soft lock (warn before reusing a mag used on a production) is specified. Threat model and per-phase security gate are in PLAN.md.

## Documentation

- [PLAN.md](PLAN.md) — locked behaviour and rules for every module.
- [docs/coding-rulebook.md](docs/coding-rulebook.md) — coding standards for maintainable, readable Rust.
- [docs/compliance-rework-plan.md](docs/compliance-rework-plan.md) — the rework to the rulebook (status at the top); `tests/run.sh fast|full` runs every check.
- [docs/formats.md](docs/formats.md) — every file format Magvault writes.
- [docs/tui-cli-parity.md](docs/tui-cli-parity.md) — every TUI action and its CLI command.
- Phase notes and reports live under `docs/`.
