# Magvault: maintainability audit, 19 December 2026

Date: 2026-12-19. Audited: `main` at `4608680`, the build under the Phase 5 retest on the test server. No code was changed for this audit.

**Status, 19 December 2026: batch 1 (section 3) is done**, `6c32dd8` to `5d80a43`, one fix per commit, each with a test that forces the failure (B5 excepted: it only moves a read off the screen thread):
- C5 `6c32dd8`, D1 `e3cc847`, B1 `44b1a5f`, A1 `04d70e2`, A2 `3a89486`, B2 `2278b32`;
- C3 `c54288a`, C9 `d86f199`, C14 `ce5e02d`, A4 `461fa2c`, B5 `3c4945b`, B11 `a99b6ca`;
- D6, the fail-closed check only, `70fc2f5`; B16 `b64896c`, B13 `5b22174`, D16 `cdbccea`;
- the `read_errors_as_defaults` measure `abcc708` (81, may only go down); C18, the D6 docs and D5's stale texts `5d80a43`.

Batch 2, step 1 is done too, `eb236e3` to `12284db`: the command line takes nothing from the TUI but the two calls that start one (D2, and B4's moves). `zmag::view`, `cliplog::view`, `library::gate::{request_words, proxy_of, ClipProxy}`, `projects::jobcard::log_line` and `util::{cut, cut_left}` are where the CLI's shared reads and words now live, and the `cli_uses_tui` measure stays at 0.

Batch 2, step 2 is done, `7dd3a60` to `a51ba03`, with no change in behaviour but one (below):
- A5: one `MODULES` table gives the dashboard menu, its letters, its keys line and the admin rule; `open_module` refuses an admin module to the producer in one place.
- A7: the Project manager and the Encoder have their own folders, and every screen's frame and F1 help are in its folder. The core `keys.rs` is 219 lines (was 674), `view.rs` 335 (was 776).
- A6: F1 and `d` are handled once, before the screen's keys, unless the screen is taking text or asking; `input::cycle_in` replaces the six copies of Tab over the panes. A test checks both keys on every screen. On the Zmag manager F1 no longer clears the status line.
- Not done: A6's per-screen key tables that would render the keys line and the F1 help. They change the text of every screen, so they come with D8 in Phase 8, when those lines change anyway.

Batch 2, step 3 is done, `94b21cf` to `7fcac13`:
- C7: `gate::ServeState { Alive, Down, Unknown }` writes and parses the wire words; the nine text comparisons are gone, and the wire is pinned by a test.
- A4 (and A12's policy): one tracker, `tui/server/requests.rs`, holds the batch that waits, what is kept for the next one, and Logging's requests that go without waiting. Its rules are tested without a terminal. One busy rule: a key that would send while a batch waits is refused on the status line with one message. Change: the Project manager, Encoder and Library no longer use a popup for it.
- A3: the Zmag manager follows a copy by its ids; Settings' "nothing to save" is its own step; an action that did not run is `Popup::Failed`; the help's closing line is added by the popup, not searched for.
- B7 is done for serve's state only. Its client parts (gate refusals, the commit status, pipeline stages, field-set candidates) go with batch 3 step 4, and the wider measure with batch 4 (D13).

Batch 2, step 4 is done, `45a0de0`: A10. `cliplog::Field` is the one field list, named by card column, with each field's kind (text, names, rating, toggle, choice). `ClipLog` reads and writes a field by kind. The screen stores the field, not an index, and its keys, form, chooser and undo dispatch on the kind. The CLI's `set` and `show` use the same list. Not done: moving `Logbook` to `tui/logging/`, which waits until the client gets Logging (Phase 8).

Batch 2, step 5 is done, `aab5d0a` to `1f5c0a3`, and with it batch 2:
- D4: `cli/commands.rs` holds `COMMANDS`, one row per command (name, help, how it runs: free, server side, client side). Dispatch, the wrong-side refusals and `help <command>` read it; tests check `magvault --help` against it. `authorized-keys` on a client now says it is a server command. Change: an unknown command is named before any config is read (contract golden updated). `FLAGS` has the four flags it lacked, and a test keeps every flag a command reads in it.
- D5: the stale texts were fixed in batch 1; a test now fails when `magvault ui --help` does not name an entry of either dashboard's menu.
- Not done: each command group still lists its sub-actions twice (its match and its "wrong arguments" arm). That goes to batch 5.

Also on 19 December, after batch 2 step 4: the Owners table in `docs/architecture.md`, checked against the compliance baseline (`tests/compliance/owners.py`); four new measures (`serve_words_outside_gate`, `shared_keys_in_screens`, `requests_outside_tracker`, `text_decisions`, the last being D13's wider measure, brought forward); the pre-push hook `tests/hooks/pre-push`; and a `CLAUDE.md` for Magvault.

Batch 3, step 1 is done, `523dc7c` to `d0519f2`:
- C1: `RequestAction::group()` (one exhaustive match) drives the log module, the admin rule, the checks and the dispatch. Every module's apply takes an `ApplyCtx` and returns one `Applied`. `RequestAction::keys()` declares each action's fields, and parse refuses a field the action does not carry (behaviour change: such a file was applied with the field ignored).
- A11, D8: one typed constructor per action (`projects/build.rs`); no writer fills a request's fields, and `requests_built_by_hand` stays at 0.
- The reader side, `3948bf8` to `d0519f2`: a request holds a typed `Body` per group (`projects/body.rs`), each field named for its meaning (a key `label`; a `zmag`, an `auto` switch or a drive `serial` where one `name` served all). Every applier and check reads its group's body through an accessor. The `/1` files are pinned byte for byte (`testdata/request-v1.txt`) and did not change.
- With that, batch 3 step 1 is done but for `/2`, below.
- `magvault-request/2` (D42) is not a refactor: its fields (types, people, species and location ids, `item:` lines) come with D39–D41's data in Phase 8. It is written then, on the typed body.

Batch 3, step 2 is done, `e09d3be` to `f22f90e`:
- C13: `textfile::atomic_write_mode` sets the mode on the temp file before the rename; `publish` writes a list for clients only when it changed; `replace_quickly` is the heartbeat's. The six copies are gone.
- C4: `layout.rs` names every spool, answer folder and file clients read, with its mode. The two `spool_dir`s that were different folders are gone.
- C2, C12: `projects/spool.rs` is the one pass for the admin's and the producers' spools and each client key's Job card and Library folders. Each file is read once and safely, ordered by `seq`, checked against its queue's rules (one match, `allowed`), applied, logged and answered. `Sender` says who sent it; it shows as before, so log lines and `created_by` do not change. Changes, client queues only: a link or folder named `.req` is refused and logged (it was read through the link); Job card requests go by `seq` (they went by file name); a failed answer is logged (the gate only timed out).

Batch 3, step 3 is done, `5685292` to `0ee0407`:
- C3: the rest was already in place. Since batch 1 (`c54288a`) the Library's and Logging's file work runs after COMMIT. Keys, Settings, zmag-auto, `log-card` and `mag-purge` change files only, with no database rows, so no COMMIT can fail after them.
- C8: a request the database is busy for waits in its spool, with the ones after it (D2's order), with one WARN; after 10 minutes it is answered. The owner decided (PLAN.md D45) that answers tell a failure from a refusal: `magvault-outcome/1` gets `status: failed` for the kinds that are not the sender's fault (`ErrorKind::is_failure`), logged as an ERROR.
- Not done: giving the ~530 `Other` error sites their kinds, and moving the `Result<_, String>` helpers to `Error`. Until then an unclassified error is a refusal. That sweep goes to batch 5, with C16.

Batch 3, step 4, the client: `fbed954` to `3bc849f`, all but B3:
- B2, B12: `client/state.rs` names every file a client keeps. B2's lock, strict reads and newer-version refusal were done in batch 1 (`textfile::rewrite`).
- B13: one `ssh_args` for the gate calls and rsync's `-e`, with one shared connection (`ControlMaster=auto`, the socket in the client folder, `ControlPersist=60`) and `ServerAliveInterval` so a dead link fails within 30 s. Checked by unit tests only (no ssh in the build workspace); the next hardware test should watch a TUI refresh.
- B8: `published.rs` owns each list serve publishes (typed row, render, parse); serve, the gate and the client cache use it. Bytes unchanged. `library-projects` stays a second list until Phase 8's catalogue.
- B4: `library::source::Source` (the database, or the gate) feeds the CLI and one screen read, `tui::library::load`, used by both TUIs. Logging's reads join it in Phase 8.
- Not done: B3, the outbox. It changes how clients send requests and where they land, which PLAN.md D42 schedules for Phase 8 with the event folder.

Batch 3, step 5 is done, `5b27a6d`: C10. The owner decided (PLAN.md D46) that the catalogue copy is a full copy, rebuilt after a commit and fetched with rsync, with no change counter. `catalog_seq` is retired; projects take their order from one counter (`next_order`); the unused `seq` on mags and clips goes at the next schema change; the spool counter is `next_request_seq`. With that, batch 3 is done but B3, which waits for Phase 8 (D42).

Batch 4 (tests), `df88501` to `7aff8b9`, all but the e2e split:
- D11: serve looks for new requests every 150 ms while it rests, so a request no longer waits up to 2 s. D10's fixed sleeps in `e2e-phase1.sh` wait for their result instead. `tests/run.sh full` went from 682–688 s to 473–530 s; the fast suite from about 150 s to 105–130 s. Kept: the contract's `tick` and two 1.1 s sleeps, which separate whole-second times.
- D12: `zmag::tool` looks on PATH first; the contract has `zpool` and `zfs` stand-ins and records the same on any machine. Not done: checking `zmags` arguments before loading, one rule for job IDs.
- D14: one fixture kit, `src/testkit.rs`, for unit and integration tests (the `testkit` feature), under `target/tmp`, removed on drop. Not done: the three zmag `Tab` builders, each a small scene of its own.
- B14: `tests/client_sync.rs` runs the client's sync against a real serve: committer down then back, a refused camera, a failed upload, an unreadable list (B1).
- D13: four measures widened and recounted (PLAN.md D47). Not done: the helper's machine-readable failing-serial line, which needs a release that ships helper and program together.
- D10, `f26caf0`: `tests/lib.sh` holds the shared helpers and one `gate`; `tests/e2e-phase1.sh` became `tests/e2e-server-client.sh`, which sources one file per area from `tests/e2e/server-client/` in order. The keys checks no longer need ffmpeg. Not done: running a part alone from a cached setup.

With that, batch 4 is done.

Batch 5 (tidy), 20 December, done unattended overnight, `3098bce` to `3b232a8`:
- D16 `3098bce`: one admin check (`projects::running_as_admin`, `cli/common.rs`'s `require_admin`), shared CLI helpers, init's setup steps once.
- D15, A15, C19, B18 `7f7a892`: explicit imports in the CLI and the server TUI's core files; `projects::Kind` (no `ingest` re-export); no `Counts` re-export; `probe::score_camera`; `probe::card_fingerprint`.
- D9 `8de653d`: `zmag::store::Station`, parsed once.
- B17 `3610ff4`: the mount point the helper reports must be an existing absolute folder (the helper's output is unchanged).
- D7 `46e757a`: `run_helper_lines`; zmag helper calls no longer take the global output sink.
- C16, part `2a7b54f`: `config::CONF_FILE`, `config::read_conf`; an unreadable magvault.conf is never "no producer keys" (a Job card is answered `failed`).
- A13 `d2251c4`: `Note { tone, text }` for status lines and notes.
- A14 `eb8eb78`: `tui/testing.rs` (shared helpers, numbered dumps) and `row_has`, used by 40 checks of padded text.
- A8, part `a25da7f`, `3b232a8`: `cardinfo::fps_choices`; `step_some` / `step_or_none`; `tui::forms::ReqField` for the three forms' requirement rows.
- A15, part `2972fe6`, `714ebd8`: history taken out of comments (dated_comments 153 → 74).
- C19 `87eaf3b`: `library::gate::LibProject`.
- B9, part `469846d`: `ProjectChoice`'s status is a `ProjectStatus`; `From<store::Project>`.
- C8, part `8af5063`: I/O failures on serve's apply path have the Io kind, so they are answered `failed`.
- A9, part `725c1f3`: `tui::input::typed_key` on `TextInput` for the Zmag manager's typed confirmations.
- Done after the owner's decisions of 20 December 2026 (PLAN.md D48–D51): C11, schema 6 with `projects.merged_into`, `30dab2c`; B9's letter-case rule, `projects::same_name` everywhere, `db3a9e8`; C16, typed `Settings` checked whole at load, `990a114`; C15, `profile-save` and `profile-delete` requests serve applies, `92efbb1`.
- Left, each for a reason: the forms' name and notes rows on `TextInput` (A8: a visible change); A9's Question widget (the two y/n questions are already small, Logging's is three-way); about 70 comments with history inside a sentence; B18's and A13's remaining tuples; D12's argument check and job-ID rule; the zmag `Tab` builders (D14); B3 (Phase 8, D42).

The five decisions in section 6 are made: 1 (main), 2 (D51, built), 3 (D52, Phase 9), 4 (D46, built), 5 (no objection; built in batch 4).

**How it was done.** Four separate reviewers read one area each, read only, from a shared brief (`maintainability-20261219/brief.md`):
- A: the server TUI;
- B: the client side;
- C: the server core;
- D: the CLI, zmags, the root helper and the tests.

None of them wrote this code. Mechanical rules were left to `tests/compliance.sh`; the reviewers looked for what it misses. Each finding cites file and line. The area reports are kept unchanged next to this file (`maintainability-20261219/A-…`, `B-…`, `C-…`, `D-…`).

Every high finding was then checked against the code again before this summary was written: C1, C3, C5, A1, A4, B1, B11, D1 and D6 were read line by line.

## 1. Verdict

**The code is careful at its edges and well tested, but it has one recurring bug and an untyped core.**

The recurring bug is a **failed read that becomes an answer**: `unwrap_or_default()` on a file or database read, so "cannot read" turns into "empty", "off", "not paused" or "not on the server". The Phase 5 test found three of these. The audit found **about twenty more** across all four areas. Three of them change data:
- the encoder marks a job done with no proxies;
- one zmag setting can wipe `magvault.conf`;
- an unreadable project list makes clients create a duplicate temp project.

The shape problem is the one the Phase 2 audit named on 3 December. The request is still one flat struct with a field for every action (M2, half done). It grew from 10 to 20 fields, `name` now means six things, and Phase 8a's request format v2 (D42) cannot be built on it. Around it:
- the spool handling is copied three times and has drifted;
- serve's state, gate refusals and pipeline stages are passed as text and matched as text;
- the CLI reaches into the TUI for domain code;
- adding a screen or a command touches about ten places.

The Phase 2 audit's file splits held. Every file is under 800 lines, the stores own their tables, and states are typed in the database. But the coupling moved into hubs (`App`, `Screen`, `Request`, the command lists) that every change still edits.

**Recommendation.** Fix the defects in section 3 first. They are small, and three of them change data. Then do batch 2 before Phase 7 and batch 3 before Phase 8a (section 5).

## 2. Measurements

| Item | Value |
|---|---|
| Rust source | 56,753 lines in 193 files. The TUI is 18,743 (33 %): server 11,137, client 6,084. |
| Tests | 490 unit tests, 11 integration test files, the behaviour contract, three e2e scripts (1,851 lines; `e2e-phase1.sh` 1,396) |
| Suites | fast about 100–170 s; full about 625–690 s |
| Compliance | 25 measures, none above baseline: 29 functions over 60 lines, 1 file over 800 (`encoder/queue.rs`, exactly 800), 32 bool parameters, 9 global statics |
| Findings | 68: A 15, B 18, C 19, D 16. 16 high, 39 medium, 13 low. About 15 are live defects (section 3). |

**The measures undercount** (D13, C's note):
- `bool_parameters` misses multi-line signatures (4 more).
- `e2e_fixed_sleeps` misses sleeps that do not start a line, and the contract script.
- `errors_matched_by_text` misses `starts_with`, `==` and the helper's "failing drive" text.
- `dated_comments` counts 14, but 69 comments carry history.
- No measure sees a read error turned into a default.
- Files and functions cluster just under the limits: `queue.rs` at 800, four functions at exactly 60, none at 61–63. That is not proof of gaming, but the limits steer where code goes.

## 3. Defects found (fix first)

These are bugs today, not shape. Most are size S.

| Id | Defect | Where | Size |
|---|---|---|---|
| C5 | A busy database read makes the encoder mark a job **done with no proxies**, and the `proxies-done` event goes out. A failed read of "paused" counts as "not paused", so paused jobs start. | `encoder/worker.rs:165`, `encoder/mod.rs:66-68` | S |
| D1 | `zmag auto on/off` reads `magvault.conf` with `unwrap_or_default()` and writes it back. An unreadable file is **replaced by one line**, and every other setting is lost. The same read turns auto-backup off silently on every worker tick. | `zmag/mod.rs:76-95` | S |
| B1 / C6 | The gate answers `projects`, `requirements`, `assignments` and `cameras` with an empty list when it cannot read them. The client overwrites its cache with that list, and `--project <real name>` then **creates a duplicate temp project**. An unreadable `producers.txt` makes a producer an operator. | `gate.rs:217-245, 404-408`, `client/caches.rs:208-221` | S |
| A1 | The popup height counts character wrap, but the text wraps at words, so **the last lines of a popup are cut**: a 60-wide Confirm lost "Send to serve" and its cancel hint (reproduced). It is the Phase 2 audit's D3, now in the shared widget. | `tui/widgets.rs:82-95` | S |
| A2 | The server TUI's own copies of the Library and zmag reads still answer wrongly on a read error. The `8e5ec11` fix covered only the gate. "Not on the server", "not started", "nothing waiting" (the bin's clear step is never offered), "no raw drives", "0 clips". | `tui/server/library/data.rs:29,47`, `zmag/data.rs:166,188-200`, `zmag/health.rs:92`, `data.rs:57-61`, `library/bins.rs:183` | M |
| — | Two more of the same: rewriting an export card whose old copy is unreadable drops `started` and `notes`; the Profile Editor's "in use" warning says "not in use" when the database cannot be read. | `library/apply.rs:175`, `profile_edit.rs:336-338` | S |
| B2 | Client state files (temps, staging, dump ledger) read a failure, or a newer format, as empty, and the next save **overwrites them**. No lock spans a TUI sync and a CLI sync. | `client/temps.rs:139-166`, `client/staging.rs:63-103, 214-277` | M |
| C3 | File changes happen inside the database transaction: export folders and cards, mag cards, `client-keys.txt`, `path.conf`, the mag-purge rename. A failed COMMIT leaves the files changed and answers "refused". A retried export create is then refused for good. | `library/apply.rs:103-109`, `projects/apply.rs:280` and the actions C3 lists | M |
| C9 | The health file says "no problems" when serve cannot read the database. Events delete unread `problem` rows. | `health.rs:195-213`, `events.rs:150-156` | S |
| C14 | One failed list export stops serve past `w.stop()`, which cuts off a running encode or zmag copy. | `serve.rs:251-260, 286-291` | S |
| A4 | `submit` overwrites a pending request batch. Key generate and Logging's `c` do not check for one, and the status line of the first batch is wiped when queued zmag requests are flushed. | `tui/server/run.rs:112-129` | M |
| B5 | After Prepare master, the client TUI runs the full `gather` on its screen thread: gate calls (up to 120 s each) and a walk of every mounted card. The **screen freezes**. | `tui/client/run.rs:154` | S |
| B11 | The client's sudo password is typed into a plain `String` on a `Debug` enum. It is not wiped on Esc. The server keeps it in `Pw`. | `tui/client/app.rs:160-166` | S |
| D6 | The root helper's USB check counts an unreadable `holders` folder as 0 holders and **allows the format**; its zmag twin refuses. Every sudoer of the helper can run every verb. | `bin/magvault-helper/main.rs:215, 362-366` | S–M |
| B16 | A failed issue flush leaves `issues.sending`, which the next flush renames over: **those lines are lost**. The comment says the opposite. | `client/issues.rs:101-115` | S |
| B13, D16 | The rsync `-e` strings join `-i <key>`, so a key path with a space breaks the upload. `zmags status` prints `zpool status` text unescaped. | `client/transport.rs:240-247, 387-394`, `cli/zmags_root.rs:87-91, 252-268` | S |

A new compliance measure belongs with this batch: count `read_to_string|read_dir|metadata|open…` followed by `unwrap_or_default|unwrap_or(|.ok()` outside tests (D13). Then the ratchet holds the line.

## 4. Themes

| Theme | Findings | What it costs |
|---|---|---|
| **The request is one flat struct** | C1, A11, D8, B3 | 20 fields, `name` with six meanings, five `is_*()` dispatch chains that must agree, any field accepted on any action. Request v2 (D42: absent versus empty, several `item:` lines) cannot be expressed. The TUI and CLI fill fields by hand, and a mistake fails only at serve. |
| **Spool handling copied and scattered** | C2, C4, C12, C13, B8, B12 | Three spool passes (only one refuses links; an unreadable request is deleted as "bad"). Paths and modes in five modules, and two `spool_dir`s that are different folders. The sender is a display string. Atomic write with a mode six times. The client's published lists have four writers. D42 moves all of these. |
| **Text as protocol** | C7, A3, B7, D9, C11 | `"serve alive"` compared in nine places. Gate refusals stripped by prefix. Pipeline stages found by substring. A zmag's station column holds `local` and `forgotten` next to real names. A merged temp's target is parsed out of a log line. The copy-done bug fixed today came from this. |
| **The CLI depends on the TUI** | D2, B4, D3, B10 | The CLI loads zmag and Logging data, the gate's wire words and a log line from `tui::`. Phase 7 rewrites Logging. Checks and log lines are copied between CLI and TUI, and the copies have drifted. |
| **Hubs every change edits** | A5, A6, A7, A10, A12, B15, D4, D5 | A new screen touches about 10 places in 6 files, and the module list is written four times. Shared keys are handled in about 12 functions, and D8's keys do not exist. A new command touches about 10 places, and the help has drifted (`authorized-keys`, "Settings (later phases)"). Logging fields are spread over a dozen matches. |
| **Copied UI pieces** | A8, A9, B6, B11, A13 | The requirements form three times, "discard changes?" three times, word wrap three times, the password popup twice (one unsafe). The pipeline questions are asked twice with different logic, and the TUI then shows CLI advice ("pass --force"). |
| **Errors without kinds** | C8, C16 | About 530 error sites make `Other`. A busy database is a permanent "refused", and the user's change is deleted. `magvault.conf` is parsed in three places, two `Settings` fields are dead. |
| **Tests slow and copied** | D10, D11, D12, D14, C17, A14, B14 | The Wave 7 e2e split was not done (1,396 lines; `gate()` defined twice). Most suite time is serve's fixed 2 s poll. The contract golden changes on a machine with ZFS. Two fixture kits that have drifted. No Rust test of the client pipelines. 58 screen assertions depend on column spacing. |
| **Docs and names** | C18, C19, B16, B18, A15, D15 | Stale module docs (serve "only handles client commits"). Re-exports (`ingest::Kind` for the project kind). `use crate::*` in every CLI file, with module names that shadow crate modules. |
| **Boundaries to decide** | C15, D6, C10 | The Profile Editor writes config files outside the one write path. The helper's verbs are open to every sudoer. "seq" has three meanings, and no update bumps the catalogue counter D41 may need. |

## 5. Proposed order of work

**Batch 1: the defects (section 3).** About 2–3 days, one fix per commit, each with a test that injects the failure. It also covers the new measure for read errors and the docs fixes in C18 and B16.

The test server is pinned to `4608680` for the retest, so these can go on main now without touching the run. They reach hardware in the build after the retest. The owner may prefer to wait until the retest closes.

**Batch 2: before Phase 7** (the Logging workflow in the TUI, D37, D39, D40). About 4–6 days.
1. Move the CLI's domain code out of `tui::`, and add a measure for it (D2, B4: `zmag::view`, `cliplog::view`, `library::gate` wire words, `util::cut`).
2. One `Module` table for the server TUI, and one key layer with per-screen key tables that render the keys line and the F1 help (A5, A6). Move the Project manager and the Encoder into their own folders (A7).
3. One request tracker in `App` (A4). `ServeState` as an enum (C7, A3, B7).
4. Logging fields by kind (A10), before the screen grows.
5. One `COMMANDS` table for the CLI, driving dispatch, refusals and help (D4, D5).

**Batch 3: before Phase 8a** (catalogue copy, claims, inbox v2). About 6–9 days.
1. The typed request: `RequestAction::group()` first, then a body per action, `/1` byte-compatible and `/2` as a second parser (C1, A11, D8).
2. One spool pass with a `Sender` type and the rules as data. One `layout` module for every folder, file and mode (C2, C4, C12, C13).
3. File effects after COMMIT (C3). Leave a request after a `Busy`, and answer "refused" only for rule errors (C8).
4. On the client: `ClientState` with a lock and strict reads (B2, B12); an outbox in place of the gate verbs (B3); one ssh command with `ControlMaster` (B13); one `published` module per list (B8); a client read source shared by the CLI and both TUIs (B4).
5. Decide C10, the catalogue counter or a full copy, with D41's design.

**Batch 4: tests** (Wave 7, any time; it pays back on every later batch). About 3–4 days.
1. `tests/lib.sh`, one e2e file per area, `wait_log` instead of fixed sleeps (D10).
2. A faster spool poll: about 150 ms for the spools, the full pass every 2 s (D11).
3. `zpool` and `zfs` doubles (D12).
4. One fixture kit behind a `testkit` feature, with `Drop` (D14, C17, A14).
5. `tests/client_sync.rs` (B14).
6. Widen the measures (D13).

**Batch 5: tidy, alongside the others.** A8, A9, A13–A15, B9, B17, B18, C11, C16, C19, D7, D9, D15, D16.

## 6. For the owner to decide

1. **When batch 1 goes in:** now on main (the test server stays on `4608680` for the retest), or after the retest closes.
2. **Profile Editor writes (C15):** make `profile-save` and `profile-delete` requests applied by serve, or record the exception in the rulebook.
3. **The root helper's verbs (D6):** gate them by a root-owned role file (`/etc/magvault/role: server|client`), or split the sudoers line by verb. This is a Phase 9 packaging decision.
4. **The catalogue copy (C10, D41):** a change counter bumped by every store write, or a full copy each time.
5. **serve's poll (D11):** a faster spool poll also makes every TUI action answer sooner. Any objection to the extra `readdir` every 150 ms?

## 7. What the Phase 2 audit asked for

| Item | Now |
|---|---|
| M1 split the big files | Held; every file is under 800 lines. The coupling moved into hubs (A5). |
| M2 typed request | Half done: the action is an enum, the fields are not (C1). |
| M3 typed states | Held for the database: a test pins the schema's `CHECK` lists to the enums. Wire and log words are still strings (C7). |
| M4 stores own their tables | Held. |
| M5 encoder split | Held. |
| M7 encoder writes logged | Held. The reads were not covered (C5). |
| M8 split the e2e | Not done; the script grew from 1,226 to 1,396 lines (D10). |
| D3 popup cut-off | Back, in the shared widget (A1). |
| Error kinds | The type exists but is barely used (C8). |

## 8. Keep

- **Keys return intents.** A key returns an `Action`, and the loop does the I/O. Almost every screen is tested on a `TestBackend` without a terminal (A, B).
- **The `Ui` trait and its `Recorder`.** The ingest stages are testable, and output stays out of the domain code (B). Extend it to the questions (B6).
- **Settings' `Step`.** The shared Settings returns a `Step` that each TUI maps to its own effect. It is the pattern to copy for other screens (A).
- **`Db::transaction`, typed rows and one owner per table** (C). The event outbox in the step's own transaction (C).
- **The trust boundaries.** `read_request` checks the link and owner on the open file. `atomic_write` refuses planted links. The gate never takes a path from its environment. `cmd.rs` is the one way to run a tool. The helper shares its rule files with the program, and a test ties every helper verb to it (C, D).
- **The CLI renders through pure `*_lines()` functions**, and its argument parser never lets an unknown option swallow the next argument (D).
- **Selection kept by id across reloads**, and secrets wiped on drop on the server (A).
