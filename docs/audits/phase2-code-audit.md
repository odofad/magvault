# Magvault — Phase 2 code audit: maintainability

Date: 2026-12-03. Audited: the code on `main` at `694404b` (Slice 4 fixes), against Phase 1
closed at `6c81d4c`. Scope: everything Phase 2 added or changed (slices 1–4: temp projects,
Project manager, producer key and Job card, Encoder), plus the shared code it leans on.
No code was changed for this audit.

## 1. Verdict

**The code is sound but is starting to sprawl.** Behaviour is well tested and well
documented. Error handling is careful: almost no `unwrap()` outside tests. Every rule traces
back to PLAN.md. Clippy is nearly clean.

The risk is shape, not quality. Phase 2 added about 6,000 lines of Rust, mostly in four big
files, and a lot of it was copied rather than shared:

- the server TUI copies the client TUI's helpers;
- the request format is one struct for every action;
- states, kinds and actions are strings spread across eight modules;
- the end-to-end tests are one 1,200-line script.

**Duplication has already caused one bug.** The cut-off "Send to serve" button in the
Slice 4 test happened because the server TUI copied the client TUI's popup code before the
client fixed its wrap handling.

Slice 5 (dashboards, telemetry) and Slice 6 (Key manager) add to exactly the files that are
already largest. **Do the cleanup in section 6 (steps 1–3) before Slice 5.** It is mostly
mechanical and needs no change in behaviour.

The audit also found **six defects** (section 5). None is urgent, but D1, D5 and D6 can
surprise an admin.

## 2. Measurements

| Item | Value |
|---|---|
| Rust source | 21,614 lines in 40 files (one crate, no library) |
| Phase 2 change in `src/` | +6,005 / −425 lines in 28 files |
| Phase 2 change in `tests/` | +790 / −49 lines in 5 files |
| Tests | 104 unit tests; Phase 0 e2e 39 checks; Phase 1 e2e 135 checks (about 7–11 min, root for some sections) |
| Clippy (`--all-targets`) | 4 warnings: an unused field `EncoderProfile::name`, items after a test module (`main.rs:841`), a needless borrow (`discover.rs:407`), `format!` inside `format!` (`tui/server.rs:896`) |
| rustfmt | Not used: `cargo fmt --check` reports 918 hunks across all 41 files; no `rustfmt.toml` |
| Lines over 120 characters | 535 (65 in `tui/server.rs`, 64 in `encoder.rs`) |
| Functions over 100 lines | 19 of 834 (50 over 60 lines) |
| `unwrap()` / `expect()` outside tests (Phase 2 modules) | 7, all on infallible cases |
| CI | None; tests run by hand |

**Largest files and functions** (Phase 2 owns or grew them):

| File | Lines | Phase 2 | Longest functions |
|---|---|---|---|
| `src/tui/app.rs` (client TUI) | 1,592 | +390 | `popup_key` 268, `enter` 112 |
| `src/tui/server.rs` (server TUI) | 1,554 | new | `popup` 158, `popup_key` 88, `encoder_key` 80 |
| `src/ingest.rs` | 1,472 | +273 | `commit_db` 135, `run` 133 |
| `src/tui/view.rs` | 1,199 | +171 | `ingest` 368, `popup` 252 |
| `src/main.rs` | 1,106 | +449 | `run` 160, `client_command_inner` 123 |
| `src/encoder.rs` | 995 | new | `run_job` 184, `apply_tx` 139 |
| `src/projects.rs` | 846 | new | `apply_tx` 127 |

## 3. What is good (keep it)

- **One write path.** Every server write goes through a request that serve applies in one
  transaction and logs. This is the best design choice in Phase 2: it makes rights, logging
  and tests uniform.
- **Traceability.** Comments cite PLAN.md sections, and `docs/phase2.md` records every
  decision and fix. A reader can find why something is the way it is.
- **Careful failure handling.** Errors become messages for the user. Temp files are renamed
  into place. Process groups are killed. Bounded waits never hang.
- **Tests that test the real thing.** Real ffmpeg encodes checked with ffprobe, a
  pseudo-terminal keyboard bot, loop-device field sets, and a stand-in ffmpeg for failures.
- **One small dependency** (ratatui). The SQLite and hash code are in-house, tested, and
  documented as a decision.

## 4. Findings

Severity: **High** = it will slow down or break the next slices; **Medium** = a real cost
now; **Low** = tidy-up.

### M1 (High). Two copies of the TUI toolkit

- `tui/server.rs` repeats the client TUI's helpers line for line: `pane`, `dim`, `warn`,
  `good`, `sel`, `centered`, and the popup frame. Each popup kind (Message, Notice, Confirm)
  repeats the same lines-plus-"any key closes" block.
- **This has already caused a bug.** The client popup sizes its height from *wrapped* lines
  (`view.rs:1193`); the server popup uses `lines.len()` (`server.rs:1182`). A long
  `custom_encode/<uuid>/…` path pushed the button out of view in the Slice 4 test.
- `tui/server.rs` is also one file holding the app state, three screens' key handling, the
  database reads (`gather`), drawing, the run loop and tests. The client TUI is already split
  into `app` / `view` / `data` / `tests`; the server TUI did not follow that pattern.
- The popup function takes `_app` (an underscore name) and then uses it.

### M2 (High). One `Request` struct for every action

- `projects::Request` has a field for every action of every module: the Project manager
  (`project`, `target`, `name`, `requirements`, `notes`) and the Encoder (`job`, `priority`,
  `mag`, `profile`, `files`). Most fields are empty for any one action.
- **Adding one action means touching about eight places:** the struct, `render`, `parse`,
  validation, an `ACTIONS` list, the dispatch in `projects::apply_tx`, the module's
  `apply_tx`, the CLI and the TUI. The Encoder did exactly this in Slice 4; the Key manager
  will do it again.
- Actions are strings in two lists (`projects::ACTIONS`, `encoder::ACTIONS`). Dispatch is by
  `contains()`, and the admin-only rule depends on which list an action is in.

### M3 (High). States, kinds and keys are strings spread across modules

- Job and clip states (`'queued'`, `'running'`, `'done'`, `'failed'`, `'cancelled'`) appear
  61 times in 8 files. Project kinds (`'real'` / `'temp'`) appear in SQL in 8 files.
  Projects have a `Kind` enum, but it is not used in SQL or in the encoder.
- Encoder actions appear as string literals 30 times.
- `meta` keys (`encoder_paused`, `encoder_backend`, …) are constants private to `encoder.rs`;
  `db.rs` has its own.
- Job output roots are built as text in one module and parsed back in another:
  `"proxies/db/{folder}"` in `ingest.rs`, and `split_once('/')` in `encoder::run_job`.
- **A typo in any of these compiles fine** and only shows up in the e2e, if at all.

### M4 (Medium). Database access has no home

- SQL is written inline wherever it is needed. `encoder_jobs` is read or written in
  `encoder.rs`, `ingest.rs`, `projects.rs` and `tui/server.rs`. `projects` and `mags` are
  each touched in 8 modules.
- **Job creation is split:** 320p jobs are inserted by `ingest::insert_proxy_job` (called from
  ingest and from the Project manager); ad-hoc jobs are inserted by `encoder::apply_tx`.
  Both write the same two tables with the same columns.
- The TUI's `gather` runs its own queries (mags with clip counts, queued-job counts) instead
  of calling the owning module.
- A schema change therefore means a grep across the tree rather than one file per table.

### M5 (Medium). `encoder.rs` does four jobs in one file

`encoder.rs` holds:
- settings, backend choice and the live backend record;
- ffmpeg arguments and process control (`encode_clip`, `kill_group`);
- the worker loop and `run_job` (184 lines);
- the queue: `jobs`, `find_job`, and `apply_tx` (139 lines, seven actions).

Slice 5 telemetry and HQ proxies will add to each of these. `apply_tx` also re-declares a
local `set_meta` closure next to the module's own `set_meta` function.

### M6 (Medium). Command handlers live in `main.rs`

- `main.rs` (1,106 lines) is argument parsing plus about 400 lines of command handlers:
  `client_projects`, `server_projects`, `client_jobcard`, `server_encoder`, staging.
- Options are two global lists (`FLAGS`, `VALUE_OPTIONS`) shared by every command; a test
  checks that they stay in sync.
- New commands keep landing here.

### M7 (Medium). The worker ignores database errors

- `encoder.rs` has 18 `let _ = db.execute(...)` calls on job and clip state. If one fails
  (for example the database is busy for more than the 5 s busy timeout), the job stays
  `running` or its progress freezes until serve restarts, and nothing is logged.
- **Error kinds are matched by text.** For example, `e.0.contains(COMMITTER_DOWN)` in
  `sync.rs`. `Error` is a single `String`, so wording changes can break behaviour.

### M8 (Medium). The e2e is one long, order-dependent script

- `tests/e2e-phase1.sh` is 1,226 lines in 27 sections.
- **Its name no longer matches its content.** About half of it now tests Phase 2.
- **The sections depend on each other.** The Encoder section uses mags, projects and the
  producer key (`dit-a`) created by earlier sections. The first `fail` stops the run, so a
  late failure costs a full 7–11 minute rerun to check a fix.
- It has 19 fixed sleeps, including seven `sleep 2.5` waits for serve to drain client log
  lines.
- 31 checks grep exact server log lines. That is intended (the log text is specified), but it
  makes wording changes expensive.
- With no Rust library target (see M9), request handling (`apply_spool`, `apply_tx`) can
  only be tested end to end. `projects.rs` (846 lines) has 4 unit tests.

### M9 (Low). One binary crate, no library

All modules are declared in `main.rs`. There is no `src/lib.rs`, so `tests/*.rs` integration
tests (with a temporary database, no processes, no root) are not possible. The cheap middle
layer of tests is missing between unit tests and the bash e2e.

### M10 (Low). Formatting and lint are not enforced

- No rustfmt configuration; the code is hand-formatted with long lines (535 over 120
  characters). A first `cargo fmt` would touch every file.
- Clippy is not part of the test gate. The current 4 warnings are small, but nothing stops
  more.
- No CI runs the unit tests or Phase 0 e2e on push.

### M11 (Low). Docs and comments carry history

- `docs/phase2.md` is 1,032 lines. It mixes the reference (decisions, settings, setup) with
  the history (every slice's fixes and results). Finding "how does X work today" means
  reading past "what changed on 2026-12-02".
- 14 code comments cite a hardware-test date ("hardware test 2026-12-03: …"). The *why* is
  useful; the date belongs in the commit message.
- `help.rs` repeats settings and behaviour from `docs/phase2.md` and PLAN.md, so there are
  three copies to keep in step.
- `Cargo.toml`'s description still says "Phases 0-1".

## 5. Defects found during the audit (not fixed)

| # | Defect | Effect | Where |
|---|---|---|---|
| D1 | `ffmpeg_path()` (and `ffprobe` likewise) is cached once per process in a `OnceLock`, including "not found". | If ffmpeg is installed while serve runs, jobs stay queued until serve is restarted. The docs and the WARN say "until it is installed". | `encoder.rs:54–76`, `probe.rs:226` |
| D2 | Producer requests are ordered by file mtime in **whole seconds**, then by file name (a random UUID). | Requests sent together (the TUI's rename + requirements) can be applied in either order. Harmless today, since both are independent, but the TUI comment says "send in order". | `projects.rs:252` |
| D3 | The server TUI popup height ignores wrapped lines. | Long lines push the last line (the button) out of view. This is the cut-off "Send to serve" in the Slice 4 report. | `tui/server.rs:1182` |
| D4 | Worker state updates ignore errors (M7). | A failed update can leave a job "running" with no log line until serve restarts. | `encoder.rs` (18 places) |
| D5 | **Two definitions of "admin".** The server TUI shows the Encoder to any account that can write the database (`read_only()`). serve accepts encoder requests only from its own uid. | `root` (or any other admin login) running `magvault ui` sees the Encoder, but every action is refused as "for the admin". | `tui/server.rs:1191`, `projects.rs:266` |
| D6 | The serve start-up log formats the backend itself ("GPU (x on y)" / "see the next line") instead of using `encoder::backend_line`. | Two wordings for the same state; the "see the next line" ordering issue in the Slice 4 report. | `serve.rs:194–203` |

D1, D5 and D6 can surprise an admin and are worth fixing with step 1 below. D2–D4 go away
with the refactors in steps 2–3.

## 6. Course of action

Each step is a separate commit or series of commits. **No step changes behaviour, the
request file format, the log wording or the database schema**, except the defect fixes,
which are called out. All existing tests stay green after each step. Effort is a rough
estimate of one focused session each.

### Step 1: guard rails (before Slice 5; small)

1. **Formatting.** Add `rustfmt.toml` (suggest `max_width = 120`,
   `use_small_heuristics = "Max"` to stay close to the current style). Run `cargo fmt` once in
   a formatting-only commit, then never mix formatting with logic.
2. **Lint.** Fix the 4 clippy warnings. Add `cargo clippy --all-targets -- -D warnings`
   to the test routine.
3. **One test entry point.** `tests/run.sh [unit|phase0|phase1|all]` that runs fmt check,
   clippy, unit tests and the e2e in order. Optional: a GitHub Actions workflow for fmt,
   clippy, unit and Phase 0 (no root needed); Phase 1 stays a manual run on the alpha server.
4. **Fix D1, D5 and D6**, each with a test:
   - **D1:** re-resolve ffmpeg/ffprobe while "not found" (cache only a found path).
   - **D5:** decide "admin" in one function (serve's rule, the uid) and use it in both
     places.
   - **D6:** log the start-up backend with `backend_line` and the reason on the same line.
5. Update `Cargo.toml`'s description.

### Step 2: shared building blocks (before Slice 5; medium)

1. **`tui/widgets.rs`** for both TUIs: styles, `pane`, `sel`, `centered`, a progress
   `bar`, and one `popup_frame(title, lines, width)` that sizes from wrapped lines. Fixes
   D3 for good.
2. **Split `tui/server.rs`** like the client: `server/app.rs` (state and keys, one
   function per screen), `server/view.rs` (drawing), `server/data.rs` (`gather`, calling
   module functions, not SQL), `server/tests.rs`.
3. **Typed vocabulary** in one place (`model.rs` or per owning module):
   - `JobStatus`, `JobType`, `ClipStatus` and `ProjectKind`, each with `as_str()` /
     `FromStr`, used in SQL parameters (`?1`) instead of string literals.
   - The meta keys as constants in `db.rs`.
   - Output roots as a small type (`OutputRoot::Proxy(folder)` /
     `OutputRoot::Custom(folder, profile)`) with one `to_string` and one `parse`.

### Step 3: module boundaries (before or alongside Slice 5; medium)

1. **Split `encoder.rs`** into:
   - `encoder/settings.rs`: settings, backend, live record;
   - `encoder/ffmpeg.rs`: arguments, `encode_clip`, process group;
   - `encoder/worker.rs`: the loop and `run_job`, broken into per-clip steps;
   - `encoder/queue.rs`: `jobs`, `find_job`, job creation for *all* job types (moving
     `insert_proxy_job` out of `ingest.rs`), and `apply_tx`, split into one function per
     action.
2. **Worker writes** go through one helper that logs a failed update (WARN encoder) instead
   of `let _ =` (fixes D4).
3. **Requests.** Keep the file format exactly as it is, but parse it into a typed action:
   - `enum Action { Create { name, requirements, notes }, Merge { project, target }, …,
     Encoder(EncoderAction) }`, where `EncoderAction` holds `Pause`, `Retry { job }`,
     `New { mag, profile, files }` and so on;
   - each action declares its fields in one place, which drives `render`, `parse` and
     validation;
   - the admin-only rule becomes a method (`action.admin_only()`) instead of list
     membership;
   - order requests by a sequence number in the request file (or nanosecond mtime) to fix
     D2.
4. **Move CLI handlers out of `main.rs`** into `cli/projects.rs`, `cli/jobcard.rs`,
   `cli/encoder.rs` and `cli/staging.rs`. `main.rs` keeps argument parsing and dispatch.
5. **Error kinds.** Give `Error` an optional kind (for example `CommitterDown`,
   `NotAdmin`) next to the message, and match on the kind instead of the text.

### Step 4: tests that scale (start in Slice 5; ongoing)

1. **Add `src/lib.rs`** (the binary becomes a thin `main`). That allows Rust integration
   tests in `tests/` with a temporary database and config: request application
   (`apply_spool` for each action, refusals, admin rule), job queueing and state changes,
   all in seconds and without root.
2. **Split the e2e by area** (setup/fixtures, ingest, client and gate, field sets, Project
   manager, Job card, Encoder) with a shared `tests/lib.sh`. Allow running one area after a
   shared setup step. Rename it so the file name says what it covers. Keep the full run as
   the gate before a hardware test.
3. **Replace fixed sleeps with polling helpers**, for example `wait_log <pattern>` instead
   of `sleep 2.5` plus grep.
4. Unit-test `projects::apply_tx` and `encoder::apply_tx` per action once step 3.3 makes
   them small.

### Step 5: docs (low effort, any time)

1. Split `docs/phase2.md` into a **reference** (behaviour, settings, setup, one section per
   module, always current) and a **changelog** (slice results, hardware-test fixes, test
   counts).
2. Keep the *why* in code comments and drop the test dates; the commit message and the
   changelog keep the history.
3. Add a unit test that every settings key read by the code is listed in `help.rs`.

### Order and budget

| Step | When | Effort | Risk |
|---|---|---|---|
| 1. Guard rails + D1, D5, D6 | Before Slice 5 | 1 session | Low: formatting is a separate commit |
| 2. Shared TUI widgets, split server TUI, typed vocabulary | Before Slice 5 | 2 sessions | Low–medium: unit tests and the keyboard bot cover the TUI |
| 3. Split encoder, typed requests, CLI modules, error kinds | Before or with Slice 5 | 2–3 sessions | Medium: the request format must stay byte-compatible (add a round-trip test first) |
| 4. Library target, Rust integration tests, e2e split | Start with Slice 5 | Ongoing | Low |
| 5. Docs split | Any time | 1 session | None |

**Rules for doing it:**
- One step per commit series.
- Run the full suite (unit, Phase 0, Phase 1 as root) after each step.
- Do a hardware retest on the alpha server after steps 1 and 3, since they touch serve and the
  encoder.
- Do not mix refactoring with Slice 5 features in one commit.
