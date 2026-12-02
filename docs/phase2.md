# Phase 2 — implementation notes and decisions

Phase 2 follows PLAN.md (commit `6c81d4c` and later). It is built in slices. Each slice
keeps the Phase 0 and Phase 1 end-to-end tests passing, and lists its decisions here.

| Slice | Scope | State |
|---|---|---|
| 1 | Schema 3; temp projects (client create / edit / delete, server ingest, upload); no auto-merge; 320p only for real projects | Hardware-tested 2026-12-02 (`0faf4bb`, retest `9839732`); test bot hardened, **ready for retest** |
| 2 | Project manager (server, `magvault-producer`, producer spool applied by `serve`) | next |
| 3 | Producer key and Job card | — |
| 4 | Encoder (320p worker, VAAPI + CPU fallback, ad-hoc jobs) | — |
| 5 | Dashboards and telemetry; Library stub | — |
| 6 | Key manager TUI | — |

## Slice 1: schema 3 and temp projects

### Schema 3

- `projects.kind`: `temp` or `real`. The column default is `temp`; the code always sets it.
- `projects.approved_at` and `projects.approved_by`: empty until the Project manager
  approves a temp (slice 2).
- `projects.requirements`: unchanged format (`fps=25 res=HD gop=intra`).
  - FPS is required for every project created from Phase 2 on.
  - The check is in the code, not in SQL.
  - Projects from schema 2 keep what they have (they may have no FPS).
- Migration 2 → 3 runs in one transaction on the first open by this build. Every existing
  project becomes `real`; nothing else changes.
- Merges will be recorded in `project_log` (slice 2). No new table is needed.
- **Journal mode.** The database moves from WAL to rollback journal (`journal_mode =
  DELETE`). PLAN.md "Producer key" requires this: `magvault-producer` opens the database
  read-only.
  - The switch happens on the first open by this build, and only when no other process
    holds the database.
  - To upgrade the server:
    1. stop `magvault serve`;
    2. run any server command, for example `magvault projects` (this migrates and switches);
    3. start `serve` again.

### Where temp projects come from

| Where | How | Notes |
|---|---|---|
| Client TUI | `n` opens the temp project screen | Name and frame rate are required; resolution, GOP and notes are optional. The temp is created at once in the client's own file. |
| Client CLI | `magvault projects new <name> --require-fps <n> [--require-resolution] [--require-gop] [--notes]` | Same rules as the TUI. |
| Client CLI | `magvault ingest --project <new name> --require-fps <n>` | Kept once the operator confirms the pull. |
| Server CLI | `magvault ingest --project <new name> --require-fps <n>` | A temp, never a real project. |
| Server `serve` | an upload whose magcard names a project UUID the server does not have | Created as a temp from the card keys `project_name`, `project_requirements` and `project_notes`. |

When the server creates a temp, `project_log` gets an INFO line: "Temp project created with
mag <folder> (by <user@host>)". `magvault projects` counts only WARN lines as warnings.

Real projects are made only in the Project manager (slice 2). Until it exists, the e2e
tests insert real projects into the database directly (`mkreal` in both scripts), and say so
in a comment.

### Resolution (`--project <name>`), client and server

This is PLAN.md "Producer key". The order is:
1. the one open **real** project with exactly that name;
2. else the one open **temp** project with that name. On the client this means a local temp
   or one the server lists;
3. else a **new temp**. It needs `--require-fps`, and it is refused if the name is in use.

Other rules:
- Two open projects of the same kind with the name: refused; pick one with `--project-id`.
- A name that only closed projects use: refused (as in Phase 0).
- `--require-*` on an existing project must match its requirements (as before).

### No auto-merge by name

- `serve` no longer attaches an upload to another project because the name matches. The
  Phase 1 rule "the server's project wins" is removed: the client's UUID is the project.
- Two offline clients that both create "Night" give two temps on the server. A temp "Night"
  can also sit beside a real "Night". The producer merges them in the Project manager.
- The client no longer drops a local project because the server lists the same name. It
  drops it only when the server lists the same UUID.
- If the server already has the UUID under another name or kind (for example the producer
  renamed the temp), the uploaded magcard is rewritten to the server's values before commit.
  This is the same mechanism as Phase 1, keyed on UUID only.

### Names

- **Client.** A new or renamed temp is refused when any project the client knows already
  uses the name (real or temp, server or local).
  - The comparison ignores letter case and surrounding spaces, so "Night" and "night " are
    the same. PLAN.md says "refuses a name already in use locally". Ignoring case is the
    safer reading for operators.
  - Exact-name resolution (above) still decides which project `--project` picks.
- **Server ingest.** Names are matched exactly, as in Phase 0.

### Edit and delete (client)

The rule is PLAN.md "Offline temp project" plus an **owner decision on 2026-12-02**.

| Temp state | Edit / delete on the client |
|---|---|
| Local, no mag assigned | Allowed. Delete always asks first: `y` in the TUI, a prompt or `--yes` on the CLI. |
| Local, at least one mag assigned here | Locked: "N mag(s) assigned here; the temp goes to the server with them". |
| Listed by the server | Locked for good: server-owned. The producer renames or merges it in the Project manager. |
| Real project | Never on the client. |

The owner decision: once a temp is synced to the server, the client never edits or deletes
it again, so no gate write verb is needed.

A mag counts as assigned from the moment it exists in staging, on a field set, or on the
server (direct route). If a copy fails, no mag exists and nothing is locked.

### Client file: `<config>/temp-projects.txt`

```
# magvault temp projects created on this client: uuid | name | requirements | created_at | mags | notes
6f0c… | Night unit | fps=25 res=HD | 2026-12-02T10:00:00Z | 20261202_ab…,20261202_cd… | B camera
```

- `mags` lists the mag folders assigned here; any entry locks the temp.
- Notes come last and cannot contain `|`.
- A temp disappears from this file when the server lists its UUID.
- Phase 1 kept client-created projects in `projects.local` and `requirements.local`. On the
  first read these become locked temps, marked `(phase 1)` in `mags`, because Phase 1 only
  wrote them at ingest. The old files are then removed.

### What the server publishes to clients

- `results/projects.txt` lines are `uuid | name | kind` (kind `real` or `temp`). PLAN.md: the
  list includes open temps, marked as temp. A client reads a two-field line from an older
  server as a real project.
- `requirements.txt` is unchanged and now includes temps.

### Magcard

| Key | When | Meaning |
|---|---|---|
| `project_kind` | every new mag | `temp` or `real`. Written after `project_status`. Reconcile does not compare it, so cards from before Phase 2 do not raise conflicts. Any card rewrite brings it up to date. |
| `project_requirements` | new temp only | The requirements the server creates the temp with. |
| `project_notes` | new temp with notes | The notes the server creates the temp with. |

### Encoding

- A 320p job (and `encoder_job_clips`) is created only when the mag's project is real.
- Clips of a temp mag keep `proxy_status = none`.
- Ingest output says "proxy none: temp project, encoded once a producer assigns it". The
  summary line says "(T) … not encoded until a producer assigns it".
- Jobs queued in Phase 0 and Phase 1 stay queued.
- Assignment creates the job (slice 2 or 4).

### TUI

- `(T)` follows the name of every temp project: dropdown, 3 Project pane and the form title.
- `n` opens the temp project screen. Its rows are:
  - Name (typed);
  - Frame rate (`←→`, required, 24/25/30/50/60);
  - Resolution (`←→`, none/4K/HD/SD);
  - GOP (`←→`, none/intra/long-GOP);
  - Notes (typed).

  `↑↓` or Tab moves between rows. Enter saves; a refusal is shown inside the form. Esc
  cancels.
- Edit and delete keys: **`e` edit** and **`Delete` delete**. They work in the 3 Project
  pane (on the chosen project) and in its dropdown (on the highlighted row). PLAN.md names
  no keys for these. Both keys are free in Ingest: `x` is abort and `d` is details.
- A locked project explains why instead of opening the form.
- F1 does nothing while the form is open, so it cannot replace the form and lose what was
  typed.
- The 3 Project pane shows one state line:
  - "Temp · local · e edit · Del delete";
  - "Temp · local · locked (mags assigned)";
  - "Temp · on the server".
- The pulled project is always sent by UUID (`--project-id`). A local temp goes to the
  server as new, from its stored name, requirements and notes.

### Tests

- **Unit tests:** 81 (was 75), all passing.
  - Schema 2 → 3 migration (kind, defaults, CHECK, journal mode).
  - Temp store: create / edit / delete, locks, Phase 1 migration, file round trip.
  - Client resolution: real, then temp, then new temp; FPS required; name in another case.
  - TUI: form, FPS required, name in use, edit prefilled, delete asks, locked states, refresh.
- **Phase 0 e2e:** passes, with new checks:
  - schema 3;
  - a new temp without FPS is refused;
  - a temp has kind `temp`, no 320p job and its project log line;
  - `(T)` in `projects`;
  - a known temp is reused;
  - reconcile of a temp mag.
- **Phase 1 e2e:** passes, with 86 checks (was 76). New checks:
  - client temp create / edit / delete / locks;
  - a temp created on the server from the magcard;
  - no auto-merge (a temp "Night" beside a real "Night");
  - the TUI bot creates a temp through the form.
  - The "server merges by name" checks are replaced, because that rule is gone.

### Known gaps (later slices)

- A temp that the producer has merged and closed refuses later uploads that name it ("closed
  projects do not receive new mags"). Slice 2 adds merge redirection: an upload naming a
  merged temp goes to its target, using the merge recorded in `project_log`.
- Assignment pull-back (`assignments` mapping; staging and field-set magcards) comes with the
  Project manager.
- `magvault projects edit` cannot clear the resolution or GOP back to none; the TUI form can.

### Fixes after the hardware test (2026-12-02, `0faf4bb` on elever and rafiki)

The test report is `docs/phase2-slice1-test-elever-20261202.md` on elever (not committed).
Two findings stay as they are, by owner decision:
- the client refuses a temp whose name matches an existing real project;
- the server still allows a temp with the same name.

1. **Wrong log line (must fix).**
   - **Bug:** a server ingest into a temp project wrote `320p proxy job queued for <folder>`
     to the daily log, although no job was created. The line was written whenever the mag
     had clips.
   - **Fix:** `commit_db` now returns whether it inserted a 320p job row in its transaction.
     The encoder log line, the ingest output (`proxy 320p job queued`) and
     `Outcome.proxy_queued` all use that value. A temp mag logs nothing on the encoder
     side, and its output says `proxy none (temp project: …)`. `serve` never wrote this
     line.
   - **Guard:** the Phase 0 e2e checks that the temp mag has no such line. It also checks
     both directions of a rule: every `320p proxy job queued for X` line in the logs has a
     320p job row for X, and every job row has its line. Reverting the fix makes this check
     fail; that was tried.
2. **TUI Prepare flake in the Phase 1 e2e (should fix).**
   - **Bug:** the test bot's `seek TEXT` matched any row that *contained* TEXT. Its
     trailing space ("`seek $LT64 `") was stripped when the line was parsed, so
     `/dev/loop1` matched a `/dev/loop1x` row. On elever, with more loop devices, the bot
     took the 96 MiB drive as master, then found no larger slave. The app was right: its
     confirmation named the drive the bot had picked.
   - **Fix:** `seek` now matches TEXT as a whole token (not followed by a letter, digit or
     `_`), and the scripts lost the trailing spaces.
   - The root section now puts the two TUI Prepare drives on `/dev/loopN` and
     `/dev/loopN0` when both are free, so names that are prefixes of each other are always
     in the test. It falls back to the first free devices.
3. **Unknown option message (should fix).**
   - **Bug:** the parser treated every option it did not know as one that takes a value. An
     unknown option at the end of a command said "`--bogus` needs a value"; in the middle,
     it swallowed the next argument.
   - **Fix:** `VALUE_OPTIONS` lists the options that take a value. Any other option (not in
     `FLAGS` either) is kept without a value, and the command reports `unknown option
     --bogus for `ingest``. Known options still say "needs a value" when the value is
     missing.
   - A unit test checks that every option the code `take`s is in `VALUE_OPTIONS`, so the
     list cannot fall out of step.
4. **Spurious re-ingest warning (should fix).**
   - **Bug:** `confirm_not_dumped` logged (and forwarded to the server) "re-ingest of an
     already dumped card …: forced" before the final "Pull …?" question. An ingest then
     refused there ("confirmation needed", or the operator said no) had logged a forced
     re-ingest that never happened.
   - **Fix:** the warning is returned to the caller and logged only after the whole ingest
     is confirmed, just before copying. The same applies to "confirmed by the operator".
   - The Phase 1 e2e checks that `--force` without `--yes` on a non-terminal is refused and
     logs no forced line on either side.

**Tests after the fixes:**
- 83 unit tests (new: unknown options, `VALUE_OPTIONS` coverage);
- Phase 0 e2e passes, with the 320p line and job guards;
- Phase 1 e2e passes with 89 checks: a refused `--force` logs nothing; an unknown option at
  the end is named; TUI Prepare runs on prefix device names.

**Noted in the test, not changed in this round:**
- Neither the command output nor the log reports the schema migration.
- The first `projects` list right after a sync can still show a temp as local: the server
  publishes its list every 2 s.
- Old 28 Nov sessions on rafiki should be restarted before the retest.

### Retest of `9839732` (2026-12-02): the Prepare flake was test timing

The retest passed except for the root TUI Prepare check: `no selectable row with
'/dev/loop90'`. On elever the bot asked for `/dev/loop6` and landed on `/dev/loop7`, even
though the names do not overlap. Pressing Down by hand moved exactly one row. **The app was
right; the test bot's timing was wrong.** No app code changed.

**Cause.** After each Down, the old `seek` read only the first chunk of output (up to
0.3 s) and checked the ▶ row. On a slower machine that chunk can be a frame that still shows
the old selection, or part of one. The bot then pressed Down again, one row too far. The
whole-name fix in `9839732` was correct but not enough.

**Hardened `seek`** in `tests/tui_pty.py`:
1. **Wait for the list.** Wait until the device name is on the screen, then until the
   program has written nothing for 0.4 s.
2. **Go to the top.** Press Up until the selection stops moving, so the start row no longer
   matters (the list starts on one of elever's system loop devices). The list does not wrap.
3. **Move one confirmed row at a time.** After each Down, wait until the screen shows the ▶
   row changed and has settled before looking or pressing again. A key is never sent on the
   strength of a half-drawn frame.
4. **Check by name.** Compare the selected row with the device as a whole token (kept from
   `9839732`). Check it again after a further 1 s of quiet, in case a list refresh moved
   the selection. Start over (at most 3 times) if it moved.

**New `waitwith A | B`.** It waits for one screen line that contains A and also B as a whole
token. The Prepare script uses it after each Enter to check that the confirmation line
("ALL DATA ON THIS DRIVE (…) WILL BE DESTROYED.") names the drive the bot meant, for master
and for slave. A wrong pick now fails at once, with the reason, instead of failing later.

**Self-test of the bot.** `tests/tui_pty_fake_list.py` is a stand-in list, not Magvault. It
recreates the hazard on any machine:
- it starts mid-list;
- it sends one more frame with the old selection after every key, and the new frame only
  0.4 s later;
- its device names are prefixes of each other.

The Phase 1 e2e now runs the bot against it first. With the old bot it picks `/dev/loop7`
for `/dev/loop6`, which is the elever symptom; with the new bot it picks `/dev/loop6`.

**Results here:**
- Phase 1 e2e passes with 90 checks, also with six extra loop devices attached as on
  elever;
- Phase 0 e2e passes;
- 83 unit tests pass.

**Not changed (from the retest notes):** a project list opened within about a second of
starting the TUI is empty until the first server list arrives. Right after a sync, a temp
shows as "local temp … locked" for a few seconds before it shows as a server temp.
