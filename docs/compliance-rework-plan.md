# Magvault — Compliance rework plan

Date: 2026-12-03. Baseline: `main` at `3b11050` (Phase 2 Slice 4 closed after the `694404b`
retest; rulebook revised). Feature development was paused for Waves 0–6 and resumed after
them (Logging, Library, Settings, Logs, Key module, Zmag manager).

## Status

**Wave 7 (tests and docs): open.** Not done yet: splitting the e2e by area with
`tests/lib.sh`, splitting `docs/phase2.md` into a reference and a changelog, and the final
compliance pass and `rework-done` tag. New code keeps to the rulebook meanwhile: the
compliance measures run in every fast suite and no count may rise.

**Wave 6 (file formats, §17, D2): done** on 2026-12-08. Step 1 (readers accept both forms,
`036686d`), step 2 (writers add the version line; deployed and short-retested at `4b38e5c`,
`dc19e56`), and D2, request sequence numbers (`f5297f3`, `3d41034`). `docs/formats.md`
lists every format.

**Wave 5 (structure and size, §2, §4, §9, §10, §18, §20): done** on 2026-12-08, `14b9617`
to `dc113f1`, then this entry. Tag `rework-w5` is on the commit that adds this entry (local:
the proxy refuses tag pushes). Moves first, then splits, one move or split per commit; the
fast suite ran on every commit and the full suite before every push.

| Step | Result | Commits |
|---|---|---|
| 1. `cli/` | `main.rs` calls `cli::run`; parser, help, dispatch and one file per command group | `14b9617` to `d1354b3` |
| 2. `encoder/` | `ffmpeg`, `settings` (and the backend), `worker`, `queue` | `78382e9` to `2f31177` |
| 3. `tui/server/` | `app`, `keys`, `view`, `data`, `run`, `tests` | `57e9bd4` to `20fb0e1` |
| 4. `projects/` | `request` (format), `apply`, `jobcard`, `pullback` | `52e9745` to `c03d15e` |
| 5. `config/` | `server`, `client`, `settings`; typed `Settings` / `ClientSettings` | `9820629` to `1638d40` |
| 6. `fieldset/` | `set`, `disks`, `usb`, `helper_call` | `bcfea3d` to `12d93ce` |
| 7. `client/` | `transport`, `caches`, `client_ingest`, `sync`, `staging`, `temps` | `8b3e037` to `7a5d55e` |
| 8. `ingest/` | Stages `check`, `verify`, `copy`, `cards`, `commit`; `naming`, `project`, the staging `guard` | `2cb0cc6` to `aebc0b4` |
| 8b. `Ui` | `say`, `progress`, `confirm`, `choose`: the CLI's `Terminal` and the TUI's `JobPane` implement it; the tests record what the pipelines tell and ask | `17058a0` to `17225e0` |
| 9. `tui/client/` | `app`, `keys`, `run`, `data`, `popups/` (one file per popup), `view/` (one file per screen) | `44824a8` to `5df6f49` |
| Errors | Call sites on `ErrorKind` (`CommitterDown`, `Refused`, `Missing`); locks through `util::lock`; no `unwrap` left | `e690e9a` to `12c3057` |
| `cmd.rs` | Every external call through `Cmd` (`spawn`, `status`, `exec`) with a timeout; the helper too | `736ce0d` to `7bdf181` |
| `gate::reply` (Q5) | Every gate answer through `reply`; a refusal exits 3, and the client reads the status, not the words | `b3d663b` to `ec5e5ad` |
| Q4 globals | The sudo password is passed to the helper call; the issue queue belongs to the client run | `3d1f7e5`, `45a0385` |
| G1–G6 (Q7) | `status`, `cards --details`, `projects show`, `encoder show`, `encoder clips` | `0ae896b` to `e3564b3` |
| Long functions | The nine functions over 100 lines split, one commit each (sync pass, encoder requests, server ingest, `commit_db`, Project manager requests, gate verbs, server popups, encoder `run_job`, client ingest `run`) | `57cf30a` to `dc113f1` |

**End-of-wave rules** (checked at `dc113f1`):
- No function over 100 lines, with or without an `#[expect]` reason
  (`functions_over_100_lines` 0, `rework_markers` 0). The longest is the client ingest's
  `run` (86 lines).
- No `src` file over 800 lines. The longest is `src/client/client_ingest.rs` (776). The one
  file the measure still counts is the e2e script `tests/e2e-phase1.sh` (1302), which is
  not under `src`.
- `main.rs` is 5 lines.

**Compliance counts** (wave start → end). No count rose.

| Measure | Start | End | Measure | Start | End |
|---|---|---|---|---|---|
| rework markers | 41 | 0 | commands outside `cmd.rs` | 14 | 0 |
| functions over 100 lines | 17 | 0 | `unsafe` outside sys / db | 1 | 0 |
| functions over 60 lines | 44 | 31 | `extern "C"` outside sys / db | 1 | 0 |
| files over 800 lines | 10 | 1 | global statics | 11 | 9 |
| `unwrap` calls | 33 | 0 | modules without unit tests | 5 | 1 |
| errors matched by text | 6 | 1 | prints in core | 21 | 3 |

What is left, on purpose: the one text match is sudo's password refusal (sudo exits with
the same status whether it or the helper refused; commented in `fieldset/helper_call.rs`);
the 9 statics are the allowed kinds (output sink, log, tool paths, signal flag); the 3
prints are the log's own fallback warning, serve's start-up line and the USB password
prompt; the module without unit tests is `magvault-helper` (its rules are tested in
`shared/rules.rs`). Unchanged: dated comments 14, modules without a doc 1, e2e fixed
sleeps 13, `bool` parameters 32; the §14 / §15 measures stay at 0. Tests: 261 → 320.

**Behaviour.** The recorded behaviour (`tests/contract/golden/`) is unchanged except:
- the new commands and their help (`status`, `cards --details`, `projects show`,
  `encoder show`, `encoder clips`);
- a refused gate command exits with status 3, not 1 (`54c5bd3`);
- the help example's date is recorded as text, not masked as the recording day (`710d224`,
  a fix to the recording, not to the program).

Not in the recording: external tools now have timeouts (gate calls and ffprobe 120 s,
`lsblk` / `df` / `id` 30 s); before, nothing limited them.

**Hardware retest:** Steps 7, 8 and 8b passed at `17225e0` with no behaviour change
(`18b5a26`). Still to retest at the wave end: the client TUI after the split, the helper
through `cmd.rs` (Prepare, Clean), the rrsync hand-off and the refusal's exit 3 over SSH,
the encoder after the `run_job` split (GPU and the CPU fallback, cancel, stop) and a client
ingest on each route (staging, set, direct).

**Wave 4 (unit tests on the data path, §7): done** on 2026-12-04, `b8e98dd` to `ce87113`.
Tag `rework-w4` is on `ce87113`. Tests only: no production line changed, and the recorded
behaviour (`tests/contract/golden/`) is unchanged across the wave.

| Item | Result | Commits |
|---|---|---|
| Fixtures | `testkit` in `lib.rs` (test builds only) and `tests/common/mod.rs`: an install made by `magvault init`, projects and mags written through the stores (with a test of the kit); integration tests under cargo's temp folder, never /tmp | `b8e98dd`, `77bb33f` |
| 1. Pure functions | `config` (+10), `ingest` (25), `reconcile` (10), `catalog` (5), `usb` (+4), `staging` (+4), `sync` (2), `log` (3), `hash_consts` (1) | `b8e98dd`, `ee6fb75`, `5ca7ac0`, `7d62167`, `ce87113` |
| 2. Integration | `tests/project_manager.rs` (13: `apply_spool` per action, refusals, the admin rule), `tests/jobcards.rs` (6), `tests/encoder_queue.rs` (8: queue transitions), `tests/ingest_commit.rs` (4: the commit with FakeRsync in rsync's place) | `77bb33f`, `ede2f07`, `e78152d` |
| 3. Regression tests | Bugs from `docs/tests/` that only the e2e covered (below): `client_ingest` (3, its first unit tests), `encoder` (+2), `util` (+1), `tests/encoder_queue.rs` (+1) and `tests/gate.rs` (4, the built binary as the forced command) | `e7bed62` |

**Regression tests added:** the re-ingest warning logged before the ingest was confirmed
(0faf4bb, fixed in 9839732); a temp mag logging a 320p job that was never created (0faf4bb,
in `tests/ingest_commit.rs`); a normal key's Job card refused without a log line (c044c85);
an encoder command from a client key refused without a line, a temp project's mag offered
for ad-hoc jobs, and `encoder status` working out the backend from the caller's config
(5d6f535); Wave 2 items A and F, and D6. **Left to the e2e:** Wave 2 item D (the line is
built inside `usb status` from lsblk), item G (the client's stderr line, in the recorded
behaviour) and the TUI Prepare flake (the test bot). Every other hardware-test bug already
had a unit test.

**Compliance counts** (wave start → end): `modules_without_unit_tests` 12 → 5. The five
left are the TUI modules (`tui/app`, `tui/view`, `tui/data`, `tui/mod`, tested from
`tui/tests.rs`) and `magvault-helper` (its rules are tested in `shared/rules.rs`); none is
on the data path. No count rose. Tests: 155 → 261 (220 library unit tests, the helper's 6,
35 integration tests).

**Notes.**
- Refusals are checked by the outcome and the database state, never by error text
  (testing guidelines §4).
- The admin rule's other-account half needs root (to give a request file another owner);
  without root it is skipped with a note. It runs in the full suite.
- One reconcile test sleeps 1.1 s: card backups are named to the second (commented).
- Setup helpers in `tests/` may unwrap, as `#[test]` functions may.
- Several tests were checked by breaking the rule they cover (project choice, copy
  verification, the admin rule, closing a temp with mags, the 320p rule, temp-mag jobs).

**Hardware retest:** none (tests only, as planned).

**Wave 3 (data layer, §14, §15): done** on 2026-12-03, `45ef4d3` to `f43edaf`. Tag
`rework-w3` is on `f43edaf`. The data layer is now owned by the stores: every table is
read and written only through its owning module, rows are read by column name through
`FromRow` / `NamedRow`, and every multi-statement write runs through `Db::transaction`.

| Step | Owner / result | Commits |
|---|---|---|
| 1. `meta` | `db::meta`, typed getters and setters | `45ef4d3` |
| 2. `encoder_jobs`, `encoder_job_clips` | `encoder::queue`; job creation of every type, the TUI and CLI go through it; the job view carries `JobStatus` / `JobType` | `30f6f11`, `e795adb`, `a5a675c`, `06ead84` |
| 3. `projects`, `project_log` | `projects::store`; a project with a NULL or unknown kind is an error, not a temp (E4) | `599b7a1`, `4f9a5af`, `6c8048c` |
| 4. `mags`, `clips`, `files`, `clip_tags`, `clip_people` | `mag::store`; the mag commit runs through `Db::transaction` | `6bfde77`, `7cefc68`, `059e13e` |
| 5. Catalog and reconcile reads, literals | Project kinds compared through `Kind`; `CommitAnswer` and the backup file's mag state are enums; the last literals are justified in place | `1f6b2eb`, `a6008bf`, `7d11b0c`, `6d25d1d` |
| 6. Actions, ignored results | A request's action is `RequestAction`; every `let _ =` is handled or carries a one-line reason | `abb1da8`, `f43edaf` |

**Final §14 / §15 counts** (wave start → end), all at 0:

| Measure | Start | End | Measure | Start | End |
|---|---|---|---|---|---|
| state literals | 113 | 0 | positional row reads | 148 | 0 |
| kind literals | 20 | 0 | SQL in the TUI or CLI | 6 | 0 |
| action literals | 56 | 0 | hand-written transactions | 1 | 0 |
| meta keys outside `db` | 4 | 0 | ignored results (`let _ =`) | 78 | 0 |
| | | | ignored database writes | 1 | 0 |

Also lower: rework markers 42 → 41, functions over 100 lines 18 → 17. No count rose.
Unit tests: 141 → 149.

**Behaviour.** The recorded behaviour (`tests/contract/golden/`) is unchanged across the
wave. One intentional change, in `f43edaf`: when serve cannot write the result file a
client waits for (verifying / committed / error), or the Project manager cannot write its
answer to a request, the failure is now logged as ERROR. Before, nothing was logged and the
client waited until its timeout. Nothing changes when the writes succeed. E4 changes
nothing for a database this program writes (the schema forbids a NULL kind).

**Hardware retest:** passed at `f17053a` on the alpha server and the field client (`63ef276`,
`docs/tests/phase3-wave3-datalayer-f17053a-20261204.md`).

**Wave 2 (defects): done** on 2026-12-03, `6bedc51` to `6a4483a` (opened by the docs
commit `5e25682`). Tag `rework-w2` is on `6a4483a` (local). Every item is one commit with a
regression test.

| Item | Result | Commit |
|---|---|---|
| D3 | Test only: a server popup with wrapped lines keeps "Send to serve" in view (fix in wave 1) | `6bedc51` |
| D1 | ffmpeg / ffprobe are looked up again while missing (only a found path is cached) | `032697d` |
| E1 | `projects::apply` and the schema migration run through `Db::transaction`: a failed `COMMIT` rolls back | `c0c2fd1` |
| E2 | The helper is started through `Cmd`, sudo with `LC_ALL=C`; `Cmd::terminal()` keeps the CLI's prompt | `7c028f1` |
| E3 | One WARN (log) and one WARNING (stderr) per unknown key in `path.conf` / `magvault.conf`, server and client | `f658563` |
| D4 | The encoder's 18 state writes log a failure as ERROR (`encoder::record`) | `fa7b5e8` |
| D5 | One rule for "admin", `projects::is_admin`: the account serve runs as; root's `ui` no longer offers the Encoder | `0dc6768` |
| D6 | serve's start-up line is `backend_line`, the reason on the same line | `9223b86` |
| A | A job names the profile it ran with (GPU, or the CPU after a fallback) | `2fe793e` |
| B | A VAAPI device error ends with a hint (`vaapi_device`, group render, `vainfo`) | `6dd3977` |
| C | e2e: `serve --once` commits an upload queued while serve is down; docs note on what `--once` sees | `ba385f7` |
| D | `usb status` says "not valid" once for an unprepared drive | `f3b3216` |
| E | Client-side Prepare and Clean refusals are logged as WARN (CLI and TUI) | `4b1521b` |
| F | No empty `.incoming/` on set drives after ingest or Clean | `b4893ba` |
| G | The client's `encoder` refusal gives the log's reason on stderr | `7f68d93` |
| H | Recent activity reads `YYYY-MM-DD.log` only, entries only, context lines under their entry | `19913a1` |
| I | A mixed card's frame-rate mismatch names its rates (`frame rate mixed: 25 fps, 50 fps …`) | `673a321` |
| J | Dropped: the operator cannot run `blkid -p` without root; the picker stays on `lsblk` and the helper (`eb51722`) is the safeguard | — |
| Retest fix | ffmpeg's cached path is checked before each job: a removed ffmpeg keeps jobs queued (one WARN), no restart needed | `18e14d6` |
| Retest fix | sudo-rs's password refusals are recognised; a refused password is logged as a refused Clean / Prepare | `6a4483a` |

**Recorded behaviour changed** only where intended, each named in its commit: D6 (serve's
start-up line), E (the Clean refusal WARN), G (the client's `encoder` error line).

**Compliance counts** (wave start → end): `ignored_results` 98 → 78, `ignored_db_writes`
19 → 1, `hand_written_transactions` 2 → 1, `commands_outside_cmd` 17 → 14,
`modules_without_unit_tests` 14 → 12, `errors_matched_by_text` 8 → 6 (only because sudo's
messages are checked on one line now; the match stays, as a commented exception, as does
ffmpeg's VAAPI device match). Unit tests: 128 → 141 (plus 6 integration tests).

**Hardware retests:** at `673a321`, everything passed except two items (ffmpeg removed
while serve runs; a wrong password under sudo-rs in the TUI), fixed in `18e14d6` and
`6a4483a`; both passed at `6a4483a` on the alpha server and the field client. Reports:
`docs/test-report-wave2-hw.md` and `docs/test-report-wave2-fixes.md` on the alpha server, not yet
committed.

**Known limits, left as they are:**
- On the command line a wrong sudo password is not recognised (sudo writes to the
  terminal, so the prompt works); the CLI prints the long "did not run" line and logs
  nothing, below sudo's own refusal.
- As root, `magvault ui` reads "producer (read-only)" in its header, although root can
  write the database.
- The start-up line and `encoder status` say "GPU" while the device is unusable for
  ffmpeg (`/dev/null`) or ffmpeg is missing; the first job then falls back or waits.
- The ingest's card summary still reads "25 fps  mixed"; only the mismatch message names
  the rates.

**Wave 1 (foundations): done** on 2026-12-03, `d7aaa3b` to `0c6cd48`, with two follow-ups
to the helper's format guard found by the hardware retests:
- `ade3657`: the guard is broad again (any set-like label, as before wave 1);
- `eb51722`: the guard judges an unmounted drive by `blkid -p` alone, never udev's records.

Hardware retests: `46332e0` (at `1164b02`), `8732b22` (at `ade3657`, failed on a stale
udev label) and `28be0fb` (at `eb51722`, passed). Tag `rework-w1` is on `eb51722` (local).

| Item | Result | Commit |
|---|---|---|
| 1. `lib.rs` | Every module is declared in `src/lib.rs` (public, for `tests/`). `main.rs` (5 lines) calls `magvault::cli::main()`; the old `main.rs` code is `src/cli.rs`, unchanged (wave 5 splits it) | `d7aaa3b` |
| 2. `ErrorKind` | `Error` has a kind (11 kinds) and a message. Every existing site is `Error::new` (kind `Other`) with `.msg()` / `.into_msg()`; io errors are `Io` | `e031ba8` |
| 3. `sys.rs` | Every libc call is behind a safe wrapper. `unsafe` outside `sys.rs` / `db/` went from 8 to 1, and `extern "C"` blocks from 6 to 1 (the 1 left is the helper's `geteuid`) | `1c90168` |
| 4. `cmd.rs` | `Cmd`: no shell, `LC_ALL=C` on request, own process group, timeout, stdin, stderr in the error (`ToolMissing` / `ToolFailed`); not used yet | `26500a8` |
| 5. db helpers | See below | `33dda7e` |
| 6. Typed vocabulary | `text_enum!` and the state, type, status and action enums, tied by tests to the schema's `CHECK` lists and to the action lists; the project kind stays `ingest::Kind` until wave 3 | `33dda7e` |
| 7. `tui/widgets.rs` | Both TUIs use it, and the copies are gone. Server popups now size from wrapped lines (D3), as the client's already did | `a6ef6b8` |
| 8. `shared/rules.rs` | See below | `0c6cd48` |

**Item 5 (db helpers).**
- `Db::transaction` rolls back on any error, including a failed `COMMIT`.
- `query_as` with `FromRow` / `NamedRow` reads columns by name. NULL is explicit: `text()`
  refuses it, `opt_text()` returns `None`.
- `SQLITE_BUSY` and `SQLITE_LOCKED` are kind `Busy`.
- Meta keys are constants in `db::meta_key`.
- `db.rs` passed 800 lines, so it is now `db/mod.rs` and `db/schema.rs`.

**Item 8 (`shared/rules.rs`).**
- It holds the mag folder name, set and drive labels, file-system labels, octal unescaping
  and the backup-file line format. The helper includes the file; the main program uses it.
- The helper now also refuses three malformed inputs the main program already refused:
  extra `|` in a mag line, a header line that isn't `key: value`, and a set label not
  starting with a letter or digit.

**Notes.**
- **No callers moved yet.** Waves 2–5 move callers onto `Cmd`, `transaction`, `FromRow` and
  the enums; Wave 1 only adds them (with tests).
- **The counter changed in four ways**, each in the commit that needed it:
  - `ignored_results` counts only `let _ =` without a comment (rulebook §15 allows
    commented cleanup);
  - errors matched by text are found through `.msg()` too;
  - `text_enum!` definitions are not counted as string literals;
  - `src/db/` counts as the database binding.
- **Unit tests:** 104 → 126. The fast and full suites passed before the push.

**Wave 0 (safety net): done** on 2026-12-03, from `09d2c9f` to `d084231` (wave 0's
references updated after the rebase), with the follow-up `c50ae09`, which normalises the
byte counts that depend on the machine; checked on the alpha server as `magvault`.

| Step | Result | Commit |
|---|---|---|
| Baseline | tag `slice4-closed` on `09d2c9f`, kept locally (this session's git proxy refuses tag pushes) | — |
| Formatting-only commit | `rustfmt.toml` (`max_width = 120`, `use_small_heuristics = "Max"`), whole tree formatted; `.git-blame-ignore-revs` | `b6181df` |
| Behaviour recording | `tests/contract/run.sh` and reference copies in `tests/contract/golden/` (see below) | `2217daa`, `ac5c535` |
| Clippy | clean with `-D warnings` | `5afc821` |
| Compliance counter | `tests/compliance.sh` with 25 measures and `tests/compliance-baseline.txt` | `d3d7d7a` |
| Test entry point | `tests/run.sh fast` and `tests/run.sh full` | `d3d7d7a` |
| Inventories | `docs/tui-cli-parity.md` (Q7), `docs/formats.md` (Q2), `docs/audits/rework-ignored-results.md` | `9b7be5c` |

**Clippy step.**
- The 4 warnings are fixed without changing any output.
- `too_many_lines` (over 100), `unwrap_used` (tests exempt) and `fn_params_excessive_bools`
  are switched on in `Cargo.toml`.
- The 42 functions that break them today carry
  `#[expect(..., reason = "rework: wave 5, ...")]`. The one test function over the limit
  carries the Q6 exemption instead.

**MSRV.** `rust-version = "1.89"`, not 1.82: the code uses `File::lock` (stable in 1.89),
and ratatui 0.30 itself needs 1.88. Clippy's `incompatible_msrv` lint checks it. The
rulebook line is corrected.

**Behaviour recording.**
- One fixed scenario (about 40 s): server, serve, client over the local test gate, a folder
  field set, Project manager, Job card, gate, and the encoder queue (paused).
- It records:
  - every command's stdout, stderr and exit code, and every command's help;
  - the log wording;
  - every text file Magvault writes;
  - the schema and meta keys.
- Generated IDs, times, paths, account and host are normalised.
- Test doubles for rsync, ffprobe and ffmpeg make it the same on every machine. Three runs
  in a row are identical. A one-word change to a log line, or one added `unwrap`, makes the
  fast suite fail (both were tried).
- The reference copies were made on the unformatted code. The formatting and clippy
  commits leave them unchanged.
- It has only been run as root here. User names are normalised, but a run as `magvault` on
  The alpha server should be done once to confirm.

**Fast and full suite.**
- `tests/run.sh fast` (about 1.5 min): rustfmt check, clippy `-D warnings`, unit tests,
  Phase 0 e2e, behaviour recording, compliance ratchet.
- `tests/run.sh full`: fast plus Phase 1 e2e as root.

**Compliance baseline** (`tests/compliance.sh --explain` shows the rule behind each line).
These counts replace the estimates in section 3 where the two differ, because the counter
defines each measure exactly:

| Measure | Count | Measure | Count |
|---|---|---|---|
| rework markers | 42 | ignored results (`let _ =`) | 100 (43 state writes) |
| functions over 100 / 60 lines | 18 / 44 | ignored database writes | 19 |
| files over 800 lines | 10 | `.unwrap()` | 33 |
| state / kind / action literals | 114 / 20 / 56 | errors matched by text | 8 |
| meta keys outside `db.rs` | 4 | prints in core code | 21 (gate 15) |
| positional row reads | 148 | `Command::new` outside `cmd.rs` | 17 |
| SQL in the TUI or CLI | 6 | `unsafe` / `extern "C"` outside `sys.rs`, `db.rs` | 8 / 6 |
| hand-written transactions | 2 | globals | 11 |
| dated comments | 14 | modules without `//!` / without unit tests | 1 / 14 |
| fixed e2e sleeps | 13 | functions with a `bool` parameter | 34 |

**Inventory results.**
- **TUI vs CLI:** every write action has a CLI command. Six read views have none (G1–G6:
  status on client and server, card details without ingesting, project details, encoder job
  details, a mag's clip list). They become new commands in wave 5.
- **File formats:** 6 have a version line; 19 need one in wave 6 (more than the "about 12"
  estimated in Q2, because the client caches and the result files count too).
- **Hardware-test bugs:** every bug fixed since Phase 2 slice 1 already has an e2e guard.
  Wave 4 adds unit tests where the code allows them.

---

**Goal:** bring all code in line with `docs/coding-rulebook.md`, without changing anything a
user, client or test can observe, except named defect fixes and the agreed format
additions. This plan replaces the "Course of action" sections of
`docs/audits/phase0-1-code-audit.md` and `docs/audits/phase2-code-audit.md`; their findings (P1–P12, M1–M11)
and defects (E1–E4, D1–D6) are the work items here.

## 1. Principles

1. **The rules protect the rework.** Before any refactor, the observable contract (CLI
   output, log lines, file formats, schema, exit codes) is captured, so drift is caught by a
   test, not by a hardware tester.
2. **Mechanical before semantic.** Formatting, moves and renames come first, each in its own
   commit, with no logic change. Logic changes then land in small diffs on a stable layout.
3. **Tests before surgery.** A module gets unit tests *before* it is split, not after.
4. **A ratchet, not a big bang.** A compliance script counts every rule violation that can
   be counted. The counts may only go down. Each wave ends with its counts at zero, or each
   remaining case justified in place.
5. **One wave at a time, always shippable.** Every commit builds and passes the suite, and
   main can be deployed to the alpha server and the field client at any time. Hardware retests come at the wave
   boundaries the rulebook requires.
6. **Behaviour changes are explicit.** Only the defect fixes (wave 2) and the format version
   lines (wave 6) change behaviour. Each is its own commit with docs and a regression test.

## 2. Decisions needed before starting

The rulebook conflicts with the code in a few places where reworking the code is not
obviously right. Each item gives a recommendation.

| # | Question | Why it matters | Recommendation |
|---|---|---|---|
| Q1 | **§13 One write path vs admin tools.** `magvault ingest` on the server, `reconcile`, `init` and USB Clean write directly, not through serve. | Taken literally, server ingest would need serve to be running, a large behaviour change to a closed phase. | Scope §13: *writes requested by another account or machine (producer, clients), and every TUI action, go through serve.* Admin CLI tools running as the serve account may write directly, under the same locks, and must log. |
| Q2 | **§17 Version line on existing formats.** About 12 formats have none: temp projects, staging `synced` / `dumps.txt`, `issues.pending`, the serve exports (`projects.txt`, `requirements.txt`, `cameras.txt`, `assignments.txt`, `producers.txt`), request `.result` files, client caches. | Adding a line changes file formats (a §8 contract), and the exports cross machines. | Allow it as an explicit format change, rolled out in two steps (section 4, wave 6). Exempt transient one-line markers: `serve.alive`, `.ready` files, the client log queue. |
| Q3 | **§7 Full suite before each commit.** Phase 1 e2e takes 7–11 min as root. | The rework is about 150–250 commits; that is 30+ hours of waiting. | Per commit: fmt, clippy, unit, Phase 0, contract check (about 2 min). Full suite before every push and at every wave end. |
| Q4 | **§19 Global state.** Besides the listed globals there are the signal flag (`interrupt.rs`), the sudo password hand-off (`fieldset.rs`) and the client issue queue (`client.rs`). | §19 names only the output sink, log and tool paths. | Add the signal flag to the allowed list (signals need it). Remove the other two: pass the password into the helper call, and make the issue queue an owned value in the client session. |
| Q5 | **§9 `println!` in core code vs the gate.** The gate's stdout *is* its protocol to clients. | `gate.rs` has 11 `println!`. | Treat the gate as a CLI surface: all its replies go through one `gate::reply` function. No other core module prints directly. |
| Q6 | **§18 Size limits for tests.** `tui/tests.rs` is 823 lines; `e2e-phase1.sh` is 1,226. | Test files have many long, flat cases. | Exempt test functions from the function limits. Keep the 800-line file limit for test files too (split by area). |
| Q7 | **§20 Every TUI action has a CLI equivalent.** Parity has never been listed. | The gaps are unknown. | Wave 0 makes the inventory. Any gap found becomes a CLI command in wave 5 (a new command, not a behaviour change). |

## 3. Baseline: rule by rule

Measured at `3b11050`.

| Rule | Measure | Now | Target |
|---|---|---|---|
| §1 Tooling | rustfmt hunks / clippy warnings | 918 / 4 | 0 / 0 with `-D warnings` |
| §1 MSRV | `rust-version` in Cargo.toml | missing | `1.82`, in README |
| §2 Structure | `main.rs` lines; `lib.rs` | 1,106; none | under 150; exists |
| §2 / §20 TUI | shared widgets; SQL in TUI | 2 copies; 3 queries | 1; 0 |
| §4 Errors | `ErrorKind`; errors matched by text | none; 5 places | exists; 0 |
| §4 Panics | `unwrap` / `expect` outside tests | 40 (14 are mutex locks) | only `expect("<invariant>")` |
| §6 Docs | comments with hardware-test dates | 14 | 0 |
| §6 Docs | modules without `//!` | 1 (`hash_consts.rs`) | 0 |
| §7 Tests | modules with no unit test (data path) | 10 (`ingest`, `client_ingest`, `sync`, `usb`, `config`, `reconcile`, `catalog`, …) | every domain module |
| §7 Tests | fixed sleeps in e2e | 26 | 0 (polling) |
| §9 Output | `println!` / `eprintln!` in core modules | 14 (gate 11, log, serve, util) | gate via `reply` only |
| §10 Commands | external calls with a timeout | 0 of about 15 | every call that can hang |
| §10 Commands | parsed output without `LC_ALL=C` | sudo | 0 |
| §14 Vocabulary | state / kind / action string literals | 61 / 19 / 30 | 0 outside `as_str()` |
| §15 Database | positional row reads (`r[0].s()`) | 138 | 0 |
| §15 Database | SQL outside the owning module | 8 modules touch `projects` and `mags` | owner only |
| §15 Database | hand-written transactions | 3 (1 misses a rollback, E1) | 1 helper |
| §15 / §4 | `let _ =` outside tests (18 on encoder state) | 99 | cleanup only, each with a comment |
| §17 Formats | formats without a version line | about 12 | 0 (after Q2) |
| §18 Size | functions over 100 / over 60 lines | 19 / 50 | 0 / justified only |
| §18 Size | files over 800 lines (src) | 8 | 0 |
| §19 Globals | globals not on the allowed list | 3 | 0 (after Q4) |
| §3 Style | functions taking a `bool` parameter | 29 | review; enums where unclear |
| Defects | open (E1–E4, D1–D6) | 10 | 0 |

## 4. Waves

Each wave is a series of small commits on `main`. A wave ends with:
- its ratchet counts at target;
- the full suite green;
- a tag (`rework-wN`);
- a hardware retest where marked.

### Wave 0: safety net (no behaviour change)

1. Tag the baseline `slice4-closed`.
2. **Formatting-only commit:** add `rustfmt.toml` (`max_width = 120`,
   `use_small_heuristics = "Max"`) and run `cargo fmt`. Add
   `.git-blame-ignore-revs` with this commit so blame stays useful.
3. **Clippy clean:** fix the 4 warnings. Add a `clippy.toml` with:
   - `too-many-lines-threshold = 100`;
   - `allow-unwrap-in-tests = true` and `allow-expect-in-tests = true`.
   
   Turn on `clippy::too_many_lines`, `clippy::unwrap_used` and `clippy::fn_params_excessive_bools`
   as warnings, and mark today's violations `#[expect(..)]` with a `// rework: wave N` note.
   That makes the remaining work visible in the code and countable.
4. **`rust-version = "1.82"`** in Cargo.toml; MSRV and edition in the README.
5. **`tests/run.sh [fast|full]`:** fmt check, clippy, unit, Phase 0, contract check; `full`
   adds Phase 1 as root.
6. **`tests/compliance.sh`:** counts every grep-able measure in section 3 (string literals in
   SQL, positional rows, `let _ = db.`, `println!` outside allowed files, hardware-test dates,
   files over 800 lines, …). The counts are compared with `tests/compliance-baseline.txt`,
   and the script fails if any count rises. Each wave lowers the baseline in the same commit
   that fixes the cases.
7. **Contract capture (characterization):** `tests/contract/` with a script that runs a
   fixed scenario (using the Phase 0 / Phase 1 e2e fixtures) and saves:
   - every CLI command's stdout, stderr and exit code;
   - the normalised server and client logs (UUIDs, times and paths replaced by tokens);
   - every written text format (magcard, backup file, exports, caches, requests and results);
   - `sqlite3 .schema`.
   
   Golden files are committed. `run.sh fast` diffs against them. Any intended change, such
   as a wave 2 or wave 6 commit, updates the goldens in the same commit, so the review shows
   the exact observable change.
8. **Inventories** (docs only): the TUI → CLI parity table (Q7), the file-format table (the
   start of `docs/formats.md`), and the list of every `let _ =` sorted into cleanup vs state.

Effort: 2 sessions. No hardware retest (only formatting, tooling and tests change).

### Wave 1: foundations (no behaviour change)

These are the building blocks the later waves use.

1. **`lib.rs`:** module declarations move there, and `main.rs` calls `magvault::cli::run()`.
   The helper stays standalone.
2. **`error.rs`:** `ErrorKind` (`NotFound`, `Refused`, `NotAdmin`, `CommitterDown`,
   `Integrity`, `Busy`, `ToolMissing`, `Io`, `Parse`, …) next to the message. `.ctx()` is
   kept. Existing `Error(String)` call sites keep compiling (kind `Other`) and move over in
   wave 5.
3. **`sys.rs`:** the one place for libc declarations, with safe wrappers (`is_root`,
   `kill_group`, `set_umask`, `localtime`, signals). It removes the duplicate `kill` and
   `geteuid`.
4. **`cmd.rs`:** a single way to run an external tool:
   - no shell;
   - `LC_ALL=C` when output is parsed;
   - its own process group;
   - a timeout (per tool, with long-running copies watched for progress, not given a wall
     clock);
   - captured stderr in the error.
5. **`db` helpers:**
   - `Db::transaction(|tx| …)`, which commits, or rolls back on every error including a
     failed COMMIT;
   - a `FromRow` trait with column-by-name access (`row.get::<String>("name")`);
   - `Value::s()` kept only for deliberate "NULL means empty" cases.
6. **Typed vocabulary:** enums with `as_str()` and `FromStr` for:
   - `JobStatus`, `ClipStatus`, `JobType`, `ProjectKind`, `ProjectStatus`, `MagStatus`;
   - request actions;
   - meta keys.
   
   Each lives in its owning module. They are not used yet (wave 3 moves callers).
7. **`tui/widgets.rs`:** styles, `pane`, `sel`, `centered`, `bar`, and one popup frame sized
   from wrapped lines. Both TUIs switch to it, and the copies are deleted.
8. **`shared/rules.rs`:** mag folder names, set labels, backup-file parsing and mount
   decoding, included by the helper (`#[path]`) and used by the main binary. It has one test
   per rule.

Effort: 2–3 sessions. No hardware retest; the contract check and the suite cover it.

### Wave 2: defects (behaviour fixes, one commit each, with a regression test)

| Defect | Fix |
|---|---|
| E1 | COMMIT failure rolls back (falls out of the wave 1 transaction helper; switch `projects::apply` to it) |
| E2 | `sudo` via `cmd.rs` with `LC_ALL=C` |
| E3 | Unknown keys in `path.conf`, `magvault.conf` and the client config: one WARN each at start |
| D1 | Cache only a *found* ffmpeg / ffprobe |
| D3 | Server popups use the shared frame (done in wave 1, regression test here) |
| D4 | Worker state writes through a logging helper; no `let _ =` |
| D5 | One `is_admin()` (serve's uid rule), used by serve and the TUI |
| D6 | serve's start-up line from `backend_line`, reason on the same line |
| E4, D2 | Waves 3 and 6 (they depend on row types and the request format) |

Also in this wave: the small Slice 4 report items, each as a separate commit (agreed
2026-12-03):
- A. finished jobs show the profile that actually ran;
- B. a readable hint for VAAPI device errors.

Added after the wave 1 retests (agreed 2026-12-03), one commit each with a regression test:
- C. an e2e test of `serve --once` committing a queued upload, and a doc note on when
  `--once` can see one;
- D. `usb status` prints "not valid" once for an unprepared drive;
- E. client-side Clean and Prepare refusals are written to the client log;
- F. no empty `.incoming/` left on set drives after ingest and Clean;
- G. the client's encoder message on stderr uses the current wording;
- J. the Prepare drive picker reads labels with `blkid -p`, as the helper does.

Investigated and reported first, fixed only after review:
- H. raw lines (df-like output, `…img: OK`) in the client's "Recent activity";
- I. a 25 fps card reported as "mixed (project requires 25 fps)".

Effort: 1–2 sessions. **Hardware retest** (serve, encoder, helper callers, sudo).

### Wave 3: data layer (§14, §15)

One table at a time, in this order. Each step is one series of commits.

1. **`meta`:** keys as constants in `db`; typed getters and setters.
2. **`encoder_jobs` / `encoder_job_clips`:** owned by `encoder::queue`.
   - Job creation for all types moves there (out of `ingest.rs`).
   - The TUI and CLI call queue functions.
   - Status enums are used in SQL.
3. **`projects` / `project_log`:** owned by `projects::store`.
   - `ingest`, `serve`, `catalog`, `main` and the TUI call it.
   - `Project` is read through `FromRow`. A NULL kind becomes an error, not a temp (E4).
4. **`mags` / `clips`:** owned by `mag::store`.
5. **The rest** (catalog and reconcile reads).

At the end of the wave: no SQL outside the owning modules, no positional rows, and no
`let _ =` on database writes. The compliance counts for §14 and §15 are at 0.

Effort: 3 sessions. **Hardware retest** (every write path is touched).

### Wave 4: unit tests on the data path (§7, before the splits)

1. Pure functions in `ingest` (names, file lists, records, progress parsing, expected hashes,
   project choice, requirements), `config` (keys, comments, paths, unknown-key WARN),
   `reconcile` (per-mag comparison), `catalog`, `sync` (pending selection), `staging`, `usb`
   (plans, refusals), using temporary directories.
2. Integration tests in `tests/*.rs` (possible now through `lib.rs`), with a temp database
   and config:
   - `apply_spool` per action, including refusals and the admin rule;
   - Job card requests;
   - encoder queue transitions;
   - ingest commit with a fake copy step.
3. One regression test per bug in `docs/tests/` that has none yet. Wave 0 lists them from
   the reports.

Effort: 2 sessions. No hardware retest (tests only).

### Wave 5: structure and size (§2, §4, §9, §10, §18, §20)

Moves first, then splits. Every move is a `git mv` plus path fixes, in its own commit.

**Target layout:**

```
src/
  main.rs            thin: calls cli::run
  lib.rs
  error.rs  log.rs  out.rs  sys.rs  cmd.rs  util.rs  time.rs  textfile.rs
  config/            server.rs, client.rs, settings.rs (typed Settings, unknown-key WARN)
  db/                connection, transaction, schema + migrations
  hash/              sha256, sha512 / C4, constants
  mag/               magcard, mhl, catalog, reconcile, store (mags, clips)
  cards/             discover, camera_meta, cardinfo, probe, profiles
  ingest/            pipeline: check → hash → copy → verify → cards → commit; naming; staging guard
  client/            transport, client_ingest, sync, staging, temps, caches, issues
  server/            serve loop, commit_upload, heartbeat, exports, gate
  projects/          store, request (format), apply, jobcard, pullback
  encoder/           settings, ffmpeg, worker, queue
  fieldset/          set, disks (lsblk), usb (Prepare / Clean), helper_call
  shared/rules.rs    included by bin/magvault-helper/main.rs
  cli/               args, one file per command group, help
  tui/
    widgets.rs
    client/          app, keys, popups/ (one file per popup), view/ (one file per screen), data, run, tests/
    server/          app, keys, view, data, run, tests
  bin/magvault-helper/main.rs (+ zmag.rs)
```

**Order:** lowest risk first, so the method is proven on less critical code.

1. `cli/` out of `main.rs`.
2. `encoder/`.
3. `tui/server/`.
4. `projects/`.
5. `config/` with typed `Settings`.
6. `fieldset/`.
7. `client/`.
8. `ingest/`. The pipeline is split into stages with a staging guard. The `Ui` interface
   (`say`, `progress`, `confirm`, `choose`) replaces prompts and prints inside the
   pipelines; the CLI and TUI implement it, and the tests record it.
9. `tui/client/`. Popups and screens are split, one key handler and one draw function each.

**In the same wave:**
- error call sites move to `ErrorKind`, and the 5 text matches go away;
- every external call goes through `cmd.rs`, with timeouts;
- the gate replies through `gate::reply` (Q5);
- the sudo password and the issue queue stop being globals (Q4);
- CLI commands are added for any TUI parity gaps (Q7).

**At the end:** no function over 100 lines without a written `#[expect]` reason, no `src`
file over 800 lines, and `main.rs` under 150 lines.

Effort: 5–6 sessions. **Hardware retest** after `ingest/` and `client/` (rulebook: ingest,
serve, encoder, helper) and once more at the wave end.

### Wave 6: file formats (§17, D2)

A two-step rollout, because the server exports and requests cross machines.

1. **Readers accept both forms**, with and without the version line. Round-trip tests for
   every format. Release, and deploy to **both** the alpha server and the field client.
2. **Writers add the version line.** Requests get a `seq:` line, so serve applies requests
   sent together in order (D2). `docs/formats.md` is completed: one row per format with its
   file, owner, version line and test. Release and deploy to both machines.

Effort: 1–2 sessions. **Hardware retest** after step 2 (client ↔ server formats).

### Wave 7: tests and docs (§6, §7)

1. **Split the e2e by area** (setup, ingest, client and gate, field sets, Project manager,
   Job card, Encoder) with `tests/lib.sh` and a shared setup. One area can be run on its own
   after setup. Rename it so the name says what it covers. Replace fixed sleeps with polling
   helpers (`wait_log`, `wait_file`).
2. **`//!` module docs** for every module (invariants, when not to use it). `# Errors` on the
   domain API that `lib.rs` exports. Hardware-test dates removed from comments (moved to the
   changelog).
3. **Split `docs/phase2.md`** into a reference (current behaviour, settings, setup) and a
   changelog. Same for phase 0 and 1 if they help.
4. **Final compliance pass:**
   - every count in section 3 at target;
   - the `rework: wave N` `#[expect]` markers gone or turned into permanent, explained
     expectations;
   - the rulebook's checklist run against the whole tree.

Effort: 2 sessions. **Final hardware retest** of the full Phase 0–2 test plan, then tag
`rework-done`. Feature work (Slice 5) resumes.

## 5. Schedule and budget

| Wave | Content | Sessions | Hardware retest |
|---|---|---|---|
| 0 | Safety net: fmt, clippy, ratchet, contract goldens, inventories | 2 | — |
| 1 | Foundations: lib, ErrorKind, sys, cmd, db helpers, enums, widgets, shared rules | 2–3 | — |
| 2 | Defects E1–E3, D1, D3–D6 | 1–2 | yes |
| 3 | Data layer: table owners, typed rows, no stringly SQL | 3 | yes |
| 4 | Unit and integration tests on the data path | 2 | — |
| 5 | Structure and size: vertical slices, splits, Ui, cmd, error kinds | 5–6 | yes (twice) |
| 6 | File formats, two-step | 1–2 | yes |
| 7 | e2e split, docs, final pass | 2 | yes (full) |
| **Total** | | **18–22 sessions** | 6 |

Waves 0 → 1 → 2 → 3 must run in that order. Wave 4 can start any time after wave 1, but must
finish before wave 5 reaches `ingest/` and `client/`. Wave 6 needs wave 3 (request types).
Wave 7 step 1 can run in parallel with wave 5.

## 6. Rules while reworking

- **No feature work** on `main` until `rework-done`. Urgent field fixes go in as their own
  commit with a regression test, and the ratchet must still pass.
- **One concern per commit:** format, move, refactor or fix. Never a move and an edit in the
  same commit.
- **Contract goldens change only in** wave 2 defect commits, wave 6 format commits and
  parity-gap commits. Each such change is named in the commit message.
- **Every push:** `tests/run.sh full`, `tests/compliance.sh`, and the git conventions in use
  (rebase on fetch; author and trailer lines).
- **Deploy order for the formats wave:** both machines take each release before the next.
  Otherwise: server first, then clients.
- **Each wave ends** with a short entry in the changelog: what moved, the counts before and
  after, and the retest report reference.

## 7. Risks

| Risk | Mitigation |
|---|---|
| A refactor silently changes a log line or output | Contract goldens on every commit; the e2e greps stay |
| Moves break `git blame` and history | `git mv` in move-only commits; `.git-blame-ignore-revs` for the formatting commit |
| The ingest / client split breaks cleanup on failure | Wave 4 tests first; the staging guard; the e2e interrupt and leftover checks; a hardware retest |
| Mixed versions on the alpha server and the field client during the formats wave | Readers first, then writers; both machines deployed per step |
| The rework drags and the rules drift again | The ratchet only goes down; each wave is short and tagged; features stay paused |
| Over-abstraction (traits and generics for their own sake) | Rulebook §8: concrete types; `Ui` and `FromRow` are the only new traits planned |
