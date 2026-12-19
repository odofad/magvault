# Area C: server core (serve, requests, stores, gate, encoder, config, events, health)

Audited at `4608680`, read only. Every finding below was checked in the code. Line numbers are at `4608680`.

## Findings

### C1 (high). A request is still one flat struct for 33 actions; adding an action touches about nine places
- `Request` has 20 fields, and most are empty for any one action (`src/projects/request.rs:146-184`). The Phase 2 audit (M2) asked for a typed action with its own fields. The action became an enum, but the struct did not change. It grew from 10 to 20 fields.
- `name` means six things: project name, client label, zmag name, `on`/`off`, drive serial, export name (`request.rs:153-155`, `checks.rs:65-100`). `notes` doubles as "what the helper said" for `drive-failing` (`checks.rs:82`). `check_fields` checks `name` as a "project name" for every action (`request.rs:291`).
- `render` and `parse` list the fields by hand, in two places (`request.rs:191-230`, `232-281`). Any action accepts any field. A `job-retry` with a `public_key:` line parses without a word.
- Groups are dispatched by `is_*()` if-chains in five places that must agree: `module()` (`request.rs:110-126`), `is_admin_only()` (`105-107`), `check_fields()` (`285-310`), `not_admin()` (`apply.rs:125-135`), `module_apply()` (`apply.rs:289-309`). None is exhaustive, so a new group compiles without being dispatched.
- Each module's `apply_tx` returns a different tuple: `String`, `(String, String)`, or `Applied = (String, String, Vec<(String, String)>)` (`apply.rs:285`). All of them take the same six-parameter pack `(cfg, db, log, r, by, now)`.
- **Phase 8a blocker.** `magvault-request/2` (PLAN.md D42) needs "present but empty clears" versus "absent keeps", and several `item:` lines. A struct of `String` defaults cannot tell absent from empty. `parse` refuses anything but `/1` (`request.rs:235`).
- **Fix:** add `RequestAction::group() -> Group` (one exhaustive match) and drive `module`, `admin_only`, the checks and the dispatch from it. Then parse into `enum Body { Project(..), Encoder(..), Log(..), Library(..), … }` with per-action fields, keep `/1` byte-compatible (the round-trip tests are already there), and add `/2` as a second parser. Put the six parameters into an `ApplyCtx`. Return one `Applied { message, project, after_commit }` struct. **L**

### C2 (high). Three copies of the spool pass, and they have drifted
- Producer and admin: `projects::apply_dir` (`src/projects/apply.rs:53-110`). Job cards: `apply_jobcards` (`src/projects/jobcard.rs:60-108`). Client Library: `apply_client_requests` / `client_request` (`src/library/apply.rs:22-63`). Each one parses, checks `request_id`, filters, applies, logs, answers and removes.
- Only the first copy refuses links (`read_request`, `apply.rs:36-50`). The client copies read with `read_to_string(..).unwrap_or_default()` (`jobcard.rs:71`, `library/apply.rs:33`). A client can rsync files into its own spool folder (`rrsync -wo <spool>/<label>`, `gate.rs:206`), and that folder holds `jobcard/` and `library/`.
- An unreadable request becomes `bad request: not a magvault-request/1 file`, and the file is deleted. The real reason (for example a permission error) is lost.
- `answer` logs a failed answer write (`apply.rs:113-122`). `answer_client` drops it silently and ignores `create_dir_all` (`jobcard.rs:173-183`), so the gate waits 30 s for nothing.
- The "who may send what" rule sits in three places: the admin check (`apply.rs:81`), "Requirements only, producer list" (`jobcard.rs:80-90`) and "Library only" (`library/apply.rs:48`). `projects::apply` itself checks nobody.
- **D42** replaces all of these with `inbox/<sender>/`. Moving three drifting copies is riskier than moving one.
- **Fix:** add one `spool::pass(dir, sender, allowed: fn(Sender, RequestAction) -> Result<()>, results)` that uses `read_request` for every spool and logs failed answers. Keep the per-sender rule as data. Add tests for a symlinked and an unreadable `.req` in a client folder. **M**

### C3 (high). File changes happen inside the database transaction, so a failed COMMIT leaves files changed and answers "refused"
- `projects::apply` runs `apply_tx` inside `db.transaction` (`apply.rs:280`). Several actions write files inside it:
  - export create: `mkdir` and `exportcard.txt` (`src/library/apply.rs:107-109`); add and start rewrite the card (`126`, `150`);
  - `log-card` and `log-revert` rewrite the mag card (`src/cliplog/apply.rs:27`, `109`);
  - `key-add` and `key-revoke` write `client-keys.txt` (`apply.rs:143-151`);
  - `settings-save` writes `path.conf` and creates folders (`src/config/roots.rs:107-116`);
  - `mag-purge` renames the mag folder (`src/zmag/apply.rs:191`).
- If COMMIT fails (`Busy` after 5 s, while a server ingest or reconcile holds the lock), the database rolls back but the files stay. The requester reads "refused".
- A retried export create is then refused for good: "… already exists in the bins" (`library/apply.rs:104-106`).
- A revoked key stays revoked in the file while the answer says it was refused.
- The Project manager already does it right: cards are rewritten after the commit (`apply.rs:258-283`).
- **Fix:** let `apply_tx` return the file work as `after_commit` effects, and run them after COMMIT, the way `rewrite_cards` does (this fits the `Applied` struct in C1). Where a file must come first (`client-keys.txt`), write it after the commit and log a failure as an ERROR naming the fix. **M**

### C4 (high). Spool and result paths, file names and modes are spread over five modules, and two pairs of functions share a name
- `serve::spool_dir` is `.clients` and `projects::spool_dir` is `.producer`. `serve::results_dir` is `.results` and `projects::results_dir` is `.producer-results` (`src/serve.rs:36-42`, `src/projects/mod.rs:79-101`). A newcomer will mix them up.
- Folder and file names: `JOBCARD_DIR` (`jobcard.rs:41`), `library::apply::CLIENT_DIR` (`library/apply.rs:16`), `gate::CLIENT_LOG`, `ALIVE_FILE` (`gate.rs:77-81`), `projects.txt` and the other lists as literals (`serve.rs:328`, `337`, `348`; `gate.rs:217-245`; `projects/mod.rs:153`).
- Modes: `0o2770`, `0o2750`, `0o700`, `0o3770` in `serve.rs:56-66`, `211-217`; `0o2770` in `gate.rs:178`; `0o640` and `0o660` in `projects/mod.rs:105` and its callers. Owners and groups are only in `docs/sop/`.
- D42 moves every one of these into `event_folder/inbox|answers`. Phase 9 packaging needs the same list for install checks or `tmpfiles.d`.
- **Fix:** add one `layout` module. It names every server folder and published file with its mode (`Spool::{Admin, Producer, Client(label, Sub)}`, `Answers::…`). serve, the gate, init and the TUI ask it. Rename or remove the duplicate `spool_dir` / `results_dir`. **M**

### C5 (high). The encoder worker turns failed database reads into wrong state: a job is marked done with no proxies made
- `run_job` reads its clips with `queue::clips_to_do(db, job).unwrap_or_default()` (`src/encoder/worker.rs:165`). When the read fails (`Busy`), `clips` is empty and `done_before = total`. The loop does nothing, and `finish` marks the job done (`worker.rs:547-563`, `queue.rs:584-590`).
- The log then says "done", and the outside scripts get a `proxies-done` event (`worker.rs:563`). The clips keep `proxy_status = pending`.
- `encoder::paused` is `db.encoder_paused().unwrap_or(false)` (`src/encoder/mod.rs:66-68`). A failed read means "not paused", so the worker starts a job the admin paused (`worker.rs:94`). `encoder-resume` is refused with "not paused" (`mod.rs:85-86`). The TUI and `status` show "not paused" (`tui/server/data.rs:19`, `cli/status.rs:111`).
- `next_queued(&db).ok().flatten()` (`worker.rs:98`) hides a broken queue forever, with no log line. The Phase 2 audit's M7 fixed the writes (`logged`); the reads were not covered.
- **Fix:** make `clips_to_do` and `paused` return `Result`. On a read error, log a WARN once and retry the job later; never reach `finish`. Add a test with an injected read failure. **S**

### C6 (medium-high). A read failure or a newer format reaches clients as an empty list, and the client overwrites its cache with it
- The gate answers `projects`, `requirements`, `assignments` and `cameras` with `read_to_string(..).unwrap_or_default()`, exit 0 (`src/gate.rs:216-247`). If the gate's account cannot read the file (the Phase 5 permission problems), the client gets "", parses no projects, and overwrites `projects.cache` (`src/client/caches.rs:208-219`). The offline fallback is lost too.
- Every Library parser returns an empty list or "no such export" for another format version (`src/library/gate.rs:115-117`, `164-173`, `237-247`, `278-307`). `docs/formats.md:91-95` writes this down as intended. `library-mags` already went from `/1` to `/2`, so an older client shows an empty Library and no error.
- Lines with a state the client does not know are dropped without a word (`status.parse().ok()?`, `library/gate.rs:170`, `244`, `315`). A new `MagStatus` in Phase 7 or 8 makes mags vanish on older clients.
- Phase 8 (D41, D42) will add and version many more lists.
- **Fix:** the gate answers `error: cannot read …` (exit 1) when a list cannot be read, and "" only when the file is missing. Parsers return `Result<Vec<_>>` and pass on the `versioned` error, so the client can say "the server is newer: update this client". An unknown state is an error or an explicit `Unknown(String)`. **S–M**

### C7 (medium). serve's state is a free string compared with `"serve alive"` in nine places
- `gate::serve_state` returns a `String` (`src/gate.rs:96-123`). Callers test it with `== "serve alive"`: `projects/request.rs:397`, `library/gate.rs:96`, `gate.rs:338`, `encoder/settings.rs:130`, `tui/server/view.rs:12`, `26`, `135`, `client/transport.rs:462`.
- Adding "serve state unknown" (finding 4 of the Phase 5 test) needed a prefix constant and new string matching in the TUI and the client.
- Log module names are free strings as well: 113 calls such as `log.warn("zmag", …)` across 13 names. `RequestAction::module()` returns more of them (`request.rs:110-126`). The log viewer and Phase 7's screens filter on them.
- **Fix:** add `enum ServeState { Alive, Down(String), Unknown(String) }`. Its `Display` gives the wire words, and one parser serves the client. Add a `LogModule` text_enum for module names. **S**

### C8 (medium). Outcomes cannot tell "refused by a rule" from "failed", and error kinds are hardly used
- Every `Err` from `apply` becomes `status: refused` and a WARN "… refused" (`src/projects/apply.rs:99-102`). The request file is then deleted. A `Busy` database (`db/mod.rs:134-140`) is reported as a permanent refusal, and the user's change is lost.
- In the code, `ErrorKind` has 12 kinds. About 530 error sites (`bail!` 341, `Error::new` 188) make `Other`, and 32 use `Error::with`. `NotAdmin` and `Integrity` are never used, though the doc names `NotAdmin` as an example (`src/error.rs:21-26`).
- About 20 functions in this area return `Result<_, String>` and are wrapped back with `map_err(Error::new)` (14 places), for example `ClipLog::check`, `textfile::versioned` and `library::check_name`. The kind is lost there.
- **Fix:** leave a `Busy` (or `Io`) request in the spool and retry it on the next pass, with one WARN. Answer "refused" only for rule errors. Give the refusal sites in `apply_tx` kinds (`Refused`, `NotFound`), and move `Result<_, String>` helpers to `Error`. **M**

### C9 (medium). Health and events treat an unreadable database as "nothing wrong"
- `health::from_db` reads every source with `unwrap_or_default()` (`src/health.rs:195-213`). The comment says this is on purpose, but the result is that a database serve cannot read gives `app-health/1` with no problems, every minute. The file exists for outside monitors.
- `Rank::RootMissing` is reused for "health file unreadable" and "not running" (`health.rs:338-340`).
- With no events folder, `Publisher::publish` reads the `problem` rows with `unwrap_or_default()` and then deletes every row (`src/events.rs:150-156`). A failed read drops the problems the health file should hear about. `'problem'` is also a literal in SQL there, which the §14 measure misses.
- **Fix:** a failed `from_db` read becomes its own problem line ("database unreadable: …", a new rank). Delete only the rows that were read. **S**

### C10 (medium). "seq" has three meanings, and the catalogue counter is not kept
- `Db::next_seq` is the `meta.catalog_seq` counter, "bumped on every catalog change; for client sync later" (`src/db/meta.rs:10-11`, `94`). Only ingest uses it (`src/ingest/commit.rs:26`).
- `projects::store::next_seq` is `MAX(projects.seq)+1` (`src/projects/store.rs:232-243`, used at `apply.rs:377`). So `projects.seq` comes from two different counters: Project manager projects get the local one, temps made at ingest get the catalogue one.
- `projects::next_seq` (re-exported from `request.rs:413`) is the spool request counter (D2).
- No update bumps any `seq`: mag status (`mag/store/mod.rs:201`), project moves (`257`), proxy status (`441`), logging, rename.
- D41's catalogue copy for clients needs to know what changed. The columns suggest that exists, and it does not.
- **Fix:** rename the three (`catalog_seq`, `project_order`, `spool_seq`). Decide whether the catalogue copy uses a change counter or a full copy. If it uses a counter, bump it in the stores' write functions, with a test per table. **M**

### C11 (medium). Where a temp project was merged is found by parsing a human log line
- `store::merged_into` reads the latest `project_log` message that starts "Merged into" and cuts a UUID out at the last `"] by "` (`src/projects/store.rs:409-430`).
- Upload routing uses it (a card naming a merged temp, `src/serve.rs:546`), and so does reopen's refusal (`apply.rs:463`). The writer is a log message (`apply.rs:406`).
- Rewording that line (log lines are a contract, but so is this) or translating it silently breaks routing.
- **Fix:** add `projects.merged_into` (schema 6, migrated from the log once). Keep the log line as text only. **S–M**

### C12 (medium). Who sent a request is a display string
- `by` is `user_name(uid)` (`apply.rs:67`, read from `/etc/passwd`, `projects/mod.rs:131-141`), `"uid 1001"` when not listed, or `"client key dit-a"` (`jobcard.rs:72`, `library/apply.rs:43`).
- That string is stored in `created_by`, `requested_by` and `approved_by` (`db/schema.rs`), and appears in messages.
- D41 claims ("`log-items` only from the mag's holder") and D42 ("the sender is taken from the folder or the file's owner") must compare senders. Comparing these strings would be fragile: a renamed account, or one missing from `/etc/passwd`, changes them.
- **Fix:** add `enum Sender { Admin(String), Producer(String), Client(Label), Program(String) }` with `Display` for the log and a stable `id()` for storage and claims. Build it in the spool pass (C2). **M**

### C13 (medium). Atomic write with a mode is re-implemented about six times, and serve publishes its lists five ways
- `textfile::atomic_write` takes no mode, so callers set it after the rename, each its own way:
  - `serve::write_readable` (`serve.rs:68-75`) uses a plain `std::fs::write` to `name.tmp`. There is no fsync and no symlink safety, unlike `atomic_write` (`textfile.rs:86-111`);
  - `health::write` (`health.rs:269-290`) copies `atomic_write` with a mode;
  - `events::write` (`events.rs:215-219`) sets the mode after the rename;
  - `keys::write` (`keys/mod.rs:115-126`) ignores a failed `chmod` on the file sshd reads;
  - `projects::set_mode` (`projects/mod.rs:105-109`) ignores it too.
- "Read the old file, compare, write, chmod" for client lists exists five times with two different writers: `serve.rs:323-353` (three lists), `jobcard.rs:44-54`, `projects/mod.rs:145-159`. D42 adds more client lists.
- **Fix:** add `atomic_write_mode(path, bytes, mode)`, which sets the mode on the temp file before the rename, and `publish(results, name, format, body)` for client lists. Then remove the copies. **S–M**

### C14 (medium). One failed list export stops serve and skips the workers' shutdown
- `export_producers(..)?`, `export_projects(..)?`, `export_assignments(..)?` and `export_cameras(..)?` sit inside the main loop (`src/serve.rs:251`, `258-260`).
- A `Busy` read in `store::list`, or a failed write, returns from `run` past `w.stop()` (`serve.rs:286-291`). `Worker` has no `Drop` (`encoder/worker.rs:21-34`), so a running encode or zmag copy is cut off by the process exit.
- **Fix:** log and continue (WARN once, as `Publisher::said` does) for these per-pass exports. Give `Worker` and the zmag worker a `Drop` that stops them. **S**

### C15 (medium). The Profile Editor writes config files outside the one write path
- `profile_edit::save` and `delete` write and remove `.cam` and `.enc` files directly from the TUI or CLI process, and log with the caller's own `by` (`src/profile_edit.rs:358-385`).
- Rulebook §13 says every server write is a request that serve applies and checks. The other config writes follow it: `settings-save` (`path.conf`) and `zmag-auto` (`magvault.conf`) are requests.
- Who may edit is decided only by the file permissions and the screen. `save` also checks `exists()` and then renames, a race with another editor.
- Phase 9's profile updates from the package (D21) and Phase 10's per-user accounts (D32) will both need one place that decides.
- **Fix:** add `profile-save` and `profile-delete` actions (admin-only). After C1 this is one group. Otherwise record the exception, with its reason, in the rulebook and PLAN.md. **M**

### C16 (medium). magvault.conf is parsed in three places, and settings stay strings until used
- `Settings` holds every value as `Option<String>`, checked where it is used (`src/config/settings.rs:44-69`). For example, `encoder` is matched in `encoder/settings.rs:23` and `log_retention_days` is parsed in `logretention`.
- `producer_keys` and `zmag_auto_backup` are parsed again from the file by their own code (`projects/jobcard.rs:19-27`, `zmag/mod.rs:76-84`). Both use `read_to_string(..).unwrap_or_default()`, so an unreadable conf reads as "no producer keys" or "auto-backup off".
- The `Settings` fields for those two keys are never read: they are dead.
- `"magvault.conf"` is a literal in six places.
- **Fix:** give `Settings` typed fields (`Encoder::{Gpu, Cpu}`, `u32` days, `Vec<Label>`, `Auto`), parsed and checked once. Add `Settings::reload(dir) -> Result<Settings>` for the values read fresh each pass. Add a `CONF_FILE` constant. **M**

### C17 (low-medium). The test fixtures are copied, and the copies have drifted
- `src/lib.rs` `testkit::mag` (`116-187`) and `tests/common/mod.rs` `mag` (`87-157`) are the same fixture. They already differ: `original_filename` is the file name in one (`lib.rs:152`) and the whole relative path in the other (`common/mod.rs:120`).
- Doc comments sit on the wrong functions in both files, from copy-editing: "SHA-256 of `bytes`" is above `clip_id` (`common/mod.rs:157-159`), and "[`mag`], plus its folder…" is above `clip_id` (`lib.rs:185-187`).
- `testkit` is `#[cfg(test)]`, so integration tests cannot share it.
- Six tests set states with raw SQL, for example `UPDATE mags SET status = 'cold'` (`library/apply.rs:223`, `library/gate.rs:349`, …).
- Phase 7 changes the mags schema (D37 folder names, many-to-many projects), so every copy will need the same edit.
- **Fix:** expose `testkit` behind a `testkit` cargo feature (dev only) and delete `tests/common`'s copies. Add `testkit::set_mag_status`. **S–M**

### C18 (low). Module docs and comments no longer match the code
- `serve.rs:1-14` says serve "in Phase 1 … only handles client commits and publishes the open-project list". It now applies every request and hosts the encoder, zmag, events and health. It still logs "serve started (client commits)" (`serve.rs:234`).
- `gate.rs:4` describes the key line "served by AuthorizedKeysCommand later, hand-written in Phase 1", but `keys/` serves it now.
- `projects/mod.rs:9-11` gives the producer spool as mode 2770 and group `magvault-producer`, while serve sets 3770 (`serve.rs:58`), and there is an admin spool. Its "Actions" list names only the 7 project actions, though dispatch for all 33 lives there.
- `request.rs:1`, `144` call `Request` "a Project manager request".
- `encoder/mod.rs:41-45` merges two doc comments, and the one on `logged` (`49-54`) describes a different item.
- `jobcard.rs:16-18` says "until the Key manager (slice 6) keeps the flag"; the Key module exists and the flag did not move.
- **Fix:** one docs-only commit. **S**

### C19 (low). Re-exports hide where project types live
- `projects::store::Kind` is re-exported as `ingest::Kind` (`src/ingest/mod.rs:104`). 30 files use `ingest::Kind` and 9 use the real path.
- `library::gate::parse_projects` builds a full `store::Project` with blank `created_at`, `approved_by` and `mags` (`library/gate.rs:115-135`), so a reader cannot tell a stored project from a wire one.
- **Fix:** import `Kind` from `projects`. Give the wire answer its own small type. **S**

## A note on the measures

- `src/encoder/queue.rs` is exactly 800 lines, and the rule counts files over 800 (`tests/compliance/measure.py:175`).
- The D34 commit (`4cf4036`) took `queue.rs` from 799 to 800 lines and put its new 59-line query in a new child module, `queue/health.rs`.
- Among this area's functions, four are exactly 60 lines (`run_job` and `ffmpeg_args` among them) and none are 61–63.
- This is not proof of gaming, but the limits are now steering where code goes. The rule (§18) says "about 800" and "about 60": count near-threshold files as a warning, or measure growth per commit.
- The §14 literal measures miss wire and log words: `"serve alive"` (C7), the event name `'problem'` in SQL (C9) and the log module names (C7).

## What the Phase 2 audit asked for, and whether it held

| Item | Status |
|---|---|
| M3 typed states | Held for the database (the schema `CHECK` ↔ enum test). |
| M4 stores own their tables | Held. |
| M5 encoder split | Held. |
| M7 encoder writes | Fixed: writes go through `logged`. Reads still swallow errors (C5). |
| D2 seq order | Done. |
| D5 one admin rule | Done. |
| M2 typed request | Half done: the action is an enum, the fields are not (C1). |
| Error kinds | The type exists but is barely adopted (C8). |

## Done well (keep)

- **`Db::transaction`, with the E1 regression test.** Rows are read by name (`FromRow`), and a test pins the schema's `CHECK` lists to the enums (`db/schema.rs:331`). Each table really does have one owning module.
- **Wire words pinned by tests.** Request actions, commit answers and the outcome round trip, with and without version lines, are each held by a test.
- **Care at trust boundaries.** `read_request` (link and owner from the open file), `atomic_write` refusing planted temp symlinks, and the gate never taking paths from its environment.
- **The event outbox.** An event is recorded in the step's own transaction, so outside scripts never hear of work that did not happen.
- **`versioned()` with a readers-first rollout.** The design is right; only the "another version → empty" reading is wrong (C6).
