# Magvault — Phase 0 and Phase 1 code audit: maintainability

Date: 2026-12-03. Audited: the code on `main` at `d9cb3bb`, limited to what Phase 0 (closed
at `a063080`) and Phase 1 (closed at `6c81d4c`) built:

- **Server ingest and storage:** ingest, magcard, MHL, catalog, reconcile, database, hashing.
- **Client side:** client ingest, transport, gate, serve's commit path, staging, sync.
- **Field sets:** discovery, camera metadata, field backup sets, USB and the root helper.
- **Client TUI**, plus config, init, logging, time and utilities.

No code was changed. This is a companion to `docs/phase2-code-audit.md`. Points that apply to
the whole repository (formatting, clippy, CI, a library target, error kinds) are described
there once and only referenced here. `docs/plan-audit-phase0-1.md` audited the *plan*; this
audits the *code*.

## 1. Verdict

**Phase 0 and Phase 1 are the strongest part of the code base. The weakest point is that
the data path has no unit tests.**

The core is careful:
- atomic writes, staging on the same filesystem, and cleanup on Ctrl+C, SIGTERM and kill -9;
- hashes checked against coreutils;
- a small root helper that trusts nothing it is given;
- an in-house SQLite binding with a SAFETY note on each unsafe block.

The end-to-end tests cover the dangerous cases: corruption, interrupts, refused uploads, and
signatures on disks.

What will cost time later:

- **The data path has no unit tests.** `ingest.rs` (1,472 lines), `client_ingest.rs`,
  `sync.rs`, `usb.rs`, `config.rs`, `reconcile.rs` and `catalog.rs` contain no `#[test]`.
  Every change to how a mag is copied, verified or committed needs the full e2e to check.
- **A handful of very long functions sit on the critical paths.** The longest is
  `client_ingest::run` at 301 lines. Each has many exits that must each clean up.
- **The client TUI concentrates its logic in a few huge functions:** `view::ingest` (368
  lines), `app::popup_key` (268) and `view::popup` (252).
- **Core code talks to the user directly.** Prompts and printing happen inside ingest and
  USB code, routed to the TUI through a global sink. It works, but it ties logic to the UI and
  makes the logic hard to test alone.
- **Errors and tool output are matched by text** in a few places, including English-only
  `sudo` messages.

The audit also found **four small defects** (section 5). None is urgent.

## 2. Measurements

| Item | Value |
|---|---|
| Rust at Phase 0 close (`a063080`) | 4,321 lines, 19 modules, 23 unit tests |
| Rust at Phase 1 close (`6c81d4c`) | 16,034 lines, 38 files, 75 unit tests |
| Phase 0 e2e (`tests/e2e.sh`) | 334 lines, 39 checks, about 20 s; real rsync when installed, else a documented test double |
| Phase 1 e2e (Phase 0/1 part of `tests/e2e-phase1.sh`) | about 680 lines before Phase 2; root needed for the loop-device field sets |
| `unsafe` | 14 blocks in `db.rs`, 3 in `interrupt.rs`, 1 each in `time.rs`, `gate.rs`, `fieldset.rs` and the helper; every one has a SAFETY comment |
| Positional row access (`r[0].s()`) | 135 places |
| External programs | rsync, ssh, sudo, lsblk, df, id, ffprobe, mkfs/mount (helper): about 15 call sites |
| Hand-written text formats | about 15 parsers / renderers (config, magcard, card info, backup file, client caches, MHL, …) |

**Modules with no unit tests** (Phase 0/1):

| File | Lines | What it does |
|---|---|---|
| `tui/app.rs` | 1,592 | client TUI state and keys (covered by `tui/tests.rs`, 20 tests, and the keyboard bot) |
| `ingest.rs` | 1,472 | server ingest: checks, hashing, rsync, verify, cards, database commit |
| `tui/view.rs` | 1,199 | client TUI drawing (covered through `tui/tests.rs` screen dumps) |
| `client_ingest.rs` | 549 | card → staging / field set / server |
| `bin/magvault-helper.rs` | 427 | the root helper (format, clean) |
| `usb.rs` | 426 | Prepare and Clean (CLI) |
| `config.rs` | 425 | `path.conf`, `magvault.conf`, client config |
| `reconcile.rs` | 269 | card vs database, integrity |
| `catalog.rs` | 259 | manifests |
| `sync.rs` | 224 | pending mags → server |

**Functions over 100 lines** (Phase 0/1 code):

| Lines | Function |
|---|---|
| 368 | `tui/view.rs` `ingest` |
| 301 | `client_ingest.rs` `run` |
| 268 | `tui/app.rs` `popup_key` |
| 252 | `tui/view.rs` `popup` |
| 166 | `tui/mod.rs` `run` |
| 160 | `main.rs` `run` |
| 158 | `gate.rs` `run` |
| 135 | `ingest.rs` `commit_db` |
| 134 | `sync.rs` `run` |
| 133 | `ingest.rs` `run` |
| 129 | `bin/magvault-helper.rs` `usb_format` |
| 123 | `serve.rs` `commit_upload`; `main.rs` `client_command_inner` |
| 115 | `discover.rs` `reference_cards` |
| 112 | `tui/app.rs` `enter` |

## 3. What is good (keep it)

- **Integrity first, everywhere:**
  - files are copied to staging on the mags filesystem, verified, then renamed;
  - cards and lists are written atomically;
  - reconcile reports problems and never fixes them.
- **Signals are handled and tested.** Ctrl+C, SIGTERM to Magvault alone, and kill -9 (with
  a warning on the next run) are each checked in the Phase 0 e2e.
- **One code path for CLI and TUI.** The TUI runs the same ingest, Prepare and Clean code
  as the CLI. That costs the global output sink (P6), but there is only one implementation to
  trust.
- **The root helper** is small, standalone, validates every argument, accepts loop devices
  only on machines that opt in, and does only two verbs.
- **The SQLite binding** is minimal and correct:
  - each statement is finalized exactly once;
  - text is copied when bound (`SQLITE_TRANSIENT`);
  - a 5 s busy timeout;
  - rollback journal mode, chosen for ZFS and documented.
- **Hash code** (SHA-256, SHA-512/C4) is in-house but tested against coreutils.
- **Control characters are escaped** on screen and in the log, and this is tested.
- **The test doubles are honest.** The fake rsync and fake lsblk say so on screen, implement
  only the options Magvault uses, and are replaced by the real tools when installed.

## 4. Findings

Severity: **High** = it will slow down or risk the next change; **Medium** = a real cost now;
**Low** = tidy-up.

### P1 (High). The data path has no unit tests

- The most critical code (copy, verify, commit, reconcile) is only tested end to end.
- The e2e coverage is good: 39 Phase 0 checks, including corruption and interrupts. But it
  is slow, and a failure points to a scenario, not a function.
- Many pure functions could be unit-tested cheaply:
  - `new_folder_name`, `is_mag_folder`, `file_entries`, `build_record`;
  - `parse_progress2`, `expected_of`, `pick_project`, `check_requirements`;
  - `config::load` (required keys, inline comments, relative paths);
  - reconcile's per-mag comparison.
- These functions also define formats that other phases rely on, such as folder names and
  record fields.

### P2 (High). Long pipelines with many exits

- `client_ingest::run` (301 lines), `ingest::run` (133), `ingest::commit_db` (135),
  `sync::run` (134), `serve::commit_upload` (123) and `usb_format` (129) are each one long
  sequence of steps.
- **Every early exit has to clean up by hand:** staging folders, `.files` lists, locks,
  partial renames. Today each path is right (the e2e checks leftovers after each failure).
  But the next step someone adds is the likely place to miss one.
- The pattern that would hold up better:
  - one function per stage (check → hash → copy → verify → cards → commit);
  - a cleanup guard that removes staging on drop unless the commit succeeded.

### P3 (High). Client TUI logic sits in a few huge functions

- `app.rs` handles 13 popup kinds in one `popup_key` (268 lines) and the Enter key in one
  `enter` (112 lines).
- `view.rs` draws the whole Ingest screen in one `ingest` function (368 lines) and every
  popup in one `popup` (252 lines).
- The state and action model is sound (`App`, `Action`, background jobs in `mod.rs`), and
  `tui/tests.rs` has 20 behaviour tests. It is the size of the units that hurts: a change to
  one popup means reading the code of all of them.
- The server TUI copied this shape (see Phase 2 audit M1). It also copied the helpers, and
  one of them before the client fixed it.

### P4 (Medium). The database layer is low-level for its callers

- Rows are read by position (`r[0].s()`, `r[3].int()`) in 135 places. Reordering a `SELECT`
  silently shifts every field.
- `Value::s()` turns NULL into `""`, and callers then default, for example
  `Kind::parse(..).unwrap_or(Kind::Temp)`. Missing data turns into a default without notice.
- Transactions are opened and closed by hand (`begin` / `commit` / `rollback`) in three
  places, each with its own error handling; one of them misses a case (defect E1).
- Suggested:
  - `db.transaction(|tx| …)`, which commits or rolls back on every path;
  - small row structs with one `from_row`, or a row helper that reads by column name, for
    the tables read in many places (`projects`, `mags`, `clips`).

### P5 (Medium). Configuration is an untyped map

- `magvault.conf` becomes a `BTreeMap<String, String>`. Each key is read and checked where it
  is used, so there is no single list of keys or defaults.
- **Unknown keys and typos are silently ignored** (defect E3).
- **`config::load` has side effects:** it sets the global ffprobe and ffmpeg paths. Loading a
  config is therefore not a pure read.
- The client config (`load_client`, 89 lines) is a separate parser with its own rules.
- Suggested: one typed `Settings` struct per side, parsed once at load, with defaults in one
  place. Unknown keys produce a warning. Tool paths are applied by the caller, not by the
  loader.

### P6 (Medium). Core code prompts and prints

- `ingest`, `client_ingest` and `usb` call `util::confirm` or read stdin, and print with
  `say!` / `out!` (26 calls in `ingest.rs`, 31 in `usb.rs`).
- The TUI receives the output through a process-wide sink (`out.rs`). This has two costs:
  - **one operation at a time per process.** That is fine today, but it shapes future
    features such as two ingests from one TUI;
  - **core functions cannot be tested** without a terminal or the global sink.
- Suggested: pass a small `Ui` interface (`say`, `progress`, `confirm`, `choose`) into the
  pipelines. The CLI and the TUI each implement it, and tests use a recording one. Do this
  together with P2, stage by stage.

### P7 (Medium). Errors and tool output matched by text

- **Matching on Magvault's own messages:**
  - `client.rs:224` treats any error containing "command refused" as an old gate;
  - `client.rs:641` matches "frame rate";
  - `usb.rs:347` matches "smaller slave is refused";
  - `sync.rs` matches `COMMITTER_DOWN`.
- Rewording a message can change behaviour, and the compiler will not notice. (The Slice 4
  gate message still contains "command refused" by luck, not by design.)
- **Matching on sudo's own messages:** `fieldset.rs:801` recognises a wrong sudo password by
  English text (defect E2).
- Suggested: error kinds (shared with Phase 2 audit step 3.5), and run external tools with
  `LC_ALL=C` wherever their output is parsed.

### P8 (Medium). The root helper repeats rules it shares with the main binary

- The helper is a separate binary on purpose: small enough to audit as root. But it
  re-implements rules the main binary also has:
  - mag folder names (`is_mag_folder`, written differently in each);
  - the field backup file (`parse_backup` vs `fieldset::BackupFile::parse`);
  - mount table decoding;
  - field-set labels.
- If the format or the rules change in one place, Clean (as root) and the client can
  disagree about which mags may be deleted.
- Suggested: keep the helper standalone. Move these few rules into one small dependency-free
  file that both binaries include (`#[path = "../shared/rules.rs"] mod rules;`). Add a test
  that runs the same cases through it.

### P9 (Low). FFI declarations are scattered

- `extern "C"` blocks are in 6 modules:
  - `kill` is declared in both `interrupt.rs` and `encoder.rs`;
  - `geteuid` in `fieldset.rs` and the helper;
  - `umask` in `gate.rs`;
  - `localtime_r` / `tzset` in `time.rs`.
- Suggested: one `sys.rs` with the libc declarations and safe wrappers (`is_root()`,
  `kill_group()`, `set_umask()`), so each unsafe call exists once. Keep `db.rs` separate; it
  is a coherent binding.

### P10 (Low). Test-only switches live in production code

- `server_transport: local` (client config) and `/etc/magvault/allow-loop-devices` (helper)
  exist for the tests. Both are documented and both are needed.
- The real SSH transport and the real `sudo` prompt are exercised only by hardware tests.
- Suggested: log a WARN at start whenever `server_transport: local` is in use, so it can
  never go unnoticed on a real client. Keep the loop-device opt-in as it is.

### P11 (Low). Hand-written formats without a map

- About 15 plain-text formats have their own parser and renderer. Examples: magcard, card
  info, the field backup file, the client caches (`projects`, `cameras`, `requirements`),
  temp projects, requests, MHL and config.
- Each is simple and most have round-trip tests. But there is no single list of which
  module owns which file, what its escaping rules are, and which version line it carries.
- Suggested: a short `docs/formats.md` with one row per format (file, owner module, version
  line, round-trip test). Add round-trip tests where missing; the client caches are the main
  gap.

### P12 (Low). Small items

- **A misplaced doc comment** in `fieldset.rs`: the doc text for `run_helper` ("Run the root
  helper: …") sits above the `SUDO_PASSWORD` static and becomes part of that static's doc.
- **The sudo password is taken and dropped after one use**, which is correct. It is not
  zeroed; acceptable for this threat model, but note it in the security section if that
  model is tightened.
- **`main.rs` dispatches every Phase 0/1 command** inside `run` (160 lines),
  `client_command_inner` (123) and `server_command` (97). This is shared with Phase 2 audit
  M6.
- **`tui/mod.rs` `run` (166 lines)** mixes the event loop with starting background jobs.

## 5. Defects found during the audit (not fixed)

| # | Defect | Effect | Where |
|---|---|---|---|
| E1 | If `COMMIT` fails in `projects::apply` (for example the database is busy past the timeout), the error is returned **without a rollback**. | serve's connection stays inside a transaction, and its next `BEGIN` fails until serve restarts. This is Phase 2 code, found while auditing the database layer; `ingest::commit_db` handles the same case correctly. | `projects.rs:522–537` |
| E2 | A wrong sudo password is recognised only by English messages from sudo. | On a non-English locale the TUI shows the generic "did not run (sudo password not accepted, or the helper refused…)" instead of "sudo did not accept the password". Nothing is written either way. | `fieldset.rs:801` |
| E3 | Unknown keys in `magvault.conf`, `path.conf` and the client config are ignored without a word. | A typo (`vaapi_devcie:`, `autoclean_trehsold:`) silently falls back to the default. | `config.rs`, `textfile::parse_config` |
| E4 | NULL columns read with `Value::s()` become `""`, and callers default from there. | Missing data is shown as a default (for example a project with no kind is a temp) instead of being reported. No case is known today; it is a trap for schema changes. | `db.rs:83` and its callers |

## 6. Course of action

These steps fit into the Phase 2 audit's plan. Steps marked **(shared)** are the same work
item there; do them once. As in that plan, **no step changes behaviour, file formats, log
wording or the database schema**, except the named defect fixes. The full suite (unit, Phase 0,
Phase 1 as root) must pass after each step.

### Step A: guard rails (with Phase 2 step 1)

1. **(shared)** rustfmt in one formatting-only commit; clippy `-D warnings`; one test entry
   point; optional CI for unit and Phase 0.
2. **Fix E1** (roll back when `COMMIT` fails) and **E2** (run `sudo` with `LC_ALL=C` and keep
   the text match, or detect a wrong password by sudo's exit status where that is reliable).
3. **Fix E3:** warn on unknown keys in every config file. A WARN on start, not a refusal, so
   existing installs keep working.
4. Move the misplaced doc comment (P12).

### Step B: unit tests for the data path (before more ingest work)

1. Unit-test the pure functions named in P1: folder names, file lists, records, rsync
   progress, expected hashes, project choice and requirements, config parsing, reconcile's
   per-mag comparison.
2. Round-trip tests for the client cache formats (P11), and a test that the helper's rules
   match the main binary's (P8), once step D.3 shares them.
3. **(shared)** The library target (Phase 2 step 4.1) lets these and the database tests live
   in `tests/*.rs` with a temporary directory.

### Step C: shape of the pipelines (before Phase 3 touches ingest or sync)

1. `db.transaction(|tx| …)` and row structs for `projects`, `mags`, `clips` (P4, fixes E4 for
   those tables by making NULL explicit).
2. Split `client_ingest::run`, `ingest::run`, `commit_db`, `sync::run` and
   `serve::commit_upload` into one function per stage. Add a staging guard that cleans up on
   drop unless committed (P2). The e2e leftover checks stay as the proof.
3. Introduce the `Ui` interface for these pipelines (P6), one pipeline at a time. Keep
   `out.rs` for the TUI until every caller is moved.
4. **(shared)** Error kinds instead of message matching (P7).

### Step D: TUI and small structure

1. **(shared)** `tui/widgets.rs` for both TUIs (Phase 2 step 2.1).
2. Split the client TUI's big functions: one key handler and one draw function per popup,
   and the Ingest screen drawn pane by pane (P3). `tui/tests.rs` and the keyboard bot stay as
   they are and must pass unchanged.
3. `sys.rs` for libc declarations (P9); the shared rules file for the helper (P8); a WARN for
   `server_transport: local` (P10).
4. `docs/formats.md` (P11).

### Order and budget

| Step | When | Effort | Risk |
|---|---|---|---|
| A. Guard rails + E1, E2, E3 | With Phase 2 step 1, before Slice 5 | ½ session extra | Low |
| B. Unit tests for the data path | Before more ingest / sync work | 1–2 sessions | None (tests only) |
| C. Pipelines: transactions, stages, `Ui`, error kinds | Before Phase 3 changes ingest or sync | 2–3 sessions | Medium: the e2e failure and interrupt checks are the safety net; hardware retest after |
| D. TUI split, `sys.rs`, helper rules, formats doc | Alongside Phase 2 step 2 | 1–2 sessions | Low–medium: the TUI tests and keyboard bot cover it |

**Rules for doing it:**
- Step B comes before step C, so the refactors have fast tests under them.
- Do a hardware retest on the alpha server and the field client after step C, because it touches ingest, sync,
  serve's commit path and the root helper's callers.
- Keep refactors and features in separate commits.
