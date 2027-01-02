# Phase 2 — implementation notes and decisions

Phase 2 follows PLAN.md (commit `6c81d4c` and later). It is built in slices. Each slice
keeps the Phase 0 and Phase 1 end-to-end tests passing, and lists its decisions here.

| Slice | Scope | State |
|---|---|---|
| 1 | Schema 3; temp projects (client create / edit / delete, server ingest, upload); no auto-merge; 320p only for real projects | **Stable** (hardware-tested 2026-12-02: `0faf4bb`, `9839732`, `192a09a`) |
| 2 | Project manager (server, `magvault-producer`, producer spool applied by `serve`); merge / approve with 320p jobs and assignment pull-back | **Closed** (hardware-tested 2026-12-02: `8f053b3`, `4fd5e5b`) |
| 3 | Producer key and Job card | **Closed** (hardware-tested 2026-12-02: `c044c85`, fixes `6bf6b2f`) |
| 4 | Encoder (320p worker, VAAPI + CPU fallback, ad-hoc jobs) | Hardware-tested 2026-12-03 (`5d6f535`, GPU on the alpha server); fixes, **ready for retest** |
| 5 | Dashboards and telemetry; Library stub | — |
| 6 | Key manager TUI | — |

## Slice 1: schema 3 and temp projects

### Schema 3

- `projects.kind`: `temp` or `real`. The column default is `temp`; the code always sets it.
- `projects.approved_at` and `projects.approved_by`: empty until the Project manager
  approves a temp (slice 2).
- `projects.requirements`: unchanged format (`fps=25 res=HD gop=intra`).
  - A project may start without a frame rate: its first card with video sets it (issue 81).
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
| Client TUI | `n` opens the temp project screen | A name is required. The frame rate comes from the card, and is asked only when its clips have several (issue 81). Resolution, GOP and notes are optional. The temp is created at once in the client's own file. |
| Client CLI | `magvault projects new <name> [--require-fps <n>] [--require-resolution] [--require-gop] [--notes]` | Same rules as the TUI. |
| Client CLI | `magvault ingest --project <new name> [--require-fps <n>]` | Kept once the operator confirms the pull. |
| Server CLI | `magvault ingest --project <new name> [--require-fps <n>]` | A temp, never a real project. |
| Server `serve` | an upload whose magcard names a project UUID the server does not have | Created as a temp from the card keys `project_name`, `project_requirements` and `project_notes`. |

When the server creates a temp, `project_log` gets an INFO line: "Made in the field, with
mag <folder> (by <user@host>)". `magvault projects` counts only WARN lines as warnings.

Real projects are made only in the Project manager (slice 2). Until it exists, the e2e
tests insert real projects into the database directly (`mkreal` in both scripts), and say so
in a comment.

### Resolution (`--project <name>`), client and server

This is PLAN.md "Producer key". The order is:
1. the one open **real** project with exactly that name;
2. else the one open **temp** project with that name. On the client this means a local temp
   or one the server lists;
3. else a **new temp**. Its frame rate is `--require-fps`, else the card's own (needed when the card's clips
   have several). It is refused if the name is in use.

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
  - Since 20 December 2026 (PLAN.md D49) `--project` also picks a project in any letter
    case: `night` finds `Night`.
- **Server ingest.** Names were matched exactly, as in Phase 0. Since D49 letter case does
  not count here either, so ingest makes no second temp `night` beside `Night`.

### Edit and delete (client)

The rule is PLAN.md "Offline temp project" plus an **owner decision on 2026-12-02**.

| Temp state | Edit / delete on the client |
|---|---|
| Local, no mag assigned | Allowed. Delete always asks first: `y` in the TUI, a prompt or `--yes` on the CLI. |
| Local, at least one mag assigned here | Locked: "2 mags are in it; it goes to the server with them, and a producer edits it there". |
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
| `project_requirements` | new temp only | The requirements the server creates the temp with; `none` when it has none (a card of photos only). |
| `project_notes` | new temp with notes | The notes the server creates the temp with. |

### Encoding

- A 320p job (and `encoder_job_clips`) is created only when the mag's project is real.
- Clips of a temp mag keep `proxy_status = none`.
- Ingest output says "proxy none: temp project, encoded once a producer assigns it". The
  summary line says "(T) … not encoded until a producer assigns it".
- Jobs queued in Phase 0 and Phase 1 stay queued.
- Assignment creates the job (slice 2 or 4).

### TUI

- The dropdown says `· made here` after the name of a project this client made, and `· from the
  field` once the server has it (Forgejo issue 100; before, `(T)`).
- `n` opens the new project's screen. Its rows are:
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
  - "made here · e edit · x delete";
  - "made here · locked (mags assigned)";
  - "from the field, waiting for a producer".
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
  - `· from the field` in `projects`;
  - a known temp is reused;
  - reconcile of a temp mag.
- **Phase 1 e2e:** passes, with 86 checks (was 76). New checks:
  - client temp create / edit / delete / locks;
  - a temp created on the server from the magcard;
  - no auto-merge (a temp "Night" beside a real "Night");
  - the TUI bot creates a temp through the form.
  - The "server merges by name" checks are replaced, because that rule is gone.

### Known gaps (later slices)

- ~~Uploads naming a merged temp are refused~~: done in slice 2 (the merge is followed).
- ~~Assignment pull-back~~: done in slice 2.
- `magvault projects edit` cannot clear the resolution or GOP back to none; the TUI form can.

### Fixes after the hardware test (2026-12-02, `0faf4bb` on the alpha server and the field client)

The test report is `docs/tests/phase2-slice1-test-station-20261202.md`.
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
     `/dev/loop1` matched a `/dev/loop1x` row. On the alpha server, with more loop devices, the bot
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
- Old 28 Nov sessions on the field client should be restarted before the retest.

### Retest of `9839732` (2026-12-02): the Prepare flake was test timing

The retest passed except for the root TUI Prepare check: `no selectable row with
'/dev/loop90'`. On <alpha-server> the bot asked for `/dev/loop6` and landed on `/dev/loop7`, even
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
   matters (the list starts on one of the alpha server's system loop devices). The list does not wrap.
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
for `/dev/loop6`, which is the alpha server symptom; with the new bot it picks `/dev/loop6`.

**Results here:**
- Phase 1 e2e passes with 90 checks, also with six extra loop devices attached as on
  The alpha server;
- Phase 0 e2e passes;
- 83 unit tests pass.

**Not changed (from the retest notes):** a project list opened within about a second of
starting the TUI is empty until the first server list arrives. Right after a sync, a temp
shows as "made here · locked" for a few seconds before it shows as "from the field".

## Slice 2: Project manager

PLAN.md "Producer key", "Project manager — Phase 2", "Assignment pull-back", "Temp project
names". Two small USB fixes from the real-USB slave check went in first (`4c89dfa`, below).

### One write path: the producer spool

Every Project manager change is a **request** that `serve` checks and applies. This holds
for both the TUI and the `magvault projects …` commands, whether run by the producer or the
admin. Nothing else writes projects.

- **Request.** A file `<incoming>/.producer/<id>.req` in `key: value` format:
  - `format: magvault-request/1`
  - `request_id` (a UUID, the same as the file name)
  - `action`
  - then `project`, `target`, `name`, `requirements` and `notes` as the action needs.

  It is written as `.tmp` and renamed, so serve never reads half a file.
- **Applying.** `serve` handles requests oldest first, each in one database transaction. It
  then writes `<incoming>/.producer-results/<id>.result` (`status: ok|refused|failed`, PLAN D45;
  `project`, `message`) and removes the request.
- **Who.** The account comes from the request file's **owner**, not from the file's
  contents. serve logs `INFO project <action> by <account>: <message>`, and `WARN … refused:
  <why>` when it refuses. Creating a real project is logged with the account that ran the
  Project manager (PLAN.md).
- **Who may send.** Decided by the spool's permissions: group `magvault-producer`, mode
  2770. The admin `magvault` owns it. Nothing else is checked: whoever can write the spool
  is a producer or the admin.
- **serve not running.** The Project manager sends nothing and says so ("serve down: …;
  the Project manager needs serve running (nothing was sent)"). A request that waited for a
  later start would surprise the producer.
- **No answer in time.** If serve is alive but has not answered within the wait (30 s by
  default; `--wait` on the CLI), the request stays queued and is applied later. The screen
  or command says that.
- **Heartbeat.** serve writes its heartbeat (`serve.alive`) to `.producer-results/` as well
  as to the clients' `.results/`, so the producer needs no access to the clients' folder.

### Actions

| Action | Rules | Effect |
|---|---|---|
| `create` | Name required; frame rate, resolution, GOP and notes optional. With no frame rate, the first mag with video sets it (issue 81). Refused if an **open real** project already has the name (any letter case). A temp may have the same name: the producer then merges it. | A real project: `approved_at` / `approved_by` set. Project log: "Real project created by …". |
| `merge` | The source must be an open **temp**; the target an open **real** project. | The temp's mags move to the target. Each mag with clips and no 320p job gets one (clips `pending`). The temp is closed and gets `approved_at` / `approved_by`. **Both project logs record the merge**; the temp's line is "Merged into <name> [<uuid>] by …". Each moved mag is re-checked against the target's requirements, and mismatches go to the target's log as WARN (see below). Server magcards are rewritten. |
| `approve` | An open temp. The new name is optional; it must not be an open real project's name. This is PLAN's "assign a new name". | The temp becomes **real** (`kind`, `approved_at`, `approved_by`; the name is kept or changed). Its mags get 320p jobs. Server magcards are rewritten. |
| `rename` | An open project (real or temp). The name must not be another open real project's. | Name changed; server magcards are rewritten. Project log line. |
| `requirements` | An open project. A frame rate that is set can be changed, not dropped. | New requirements, used for later ingests only. Old mags are not rewritten (PLAN.md). Project log line "Requirements changed from … to … by …". |
| `close` | Open project. A temp **with mags** is refused ("merged or approved, not closed"). An empty temp may be closed. | Hidden from ingest and from clients; files never move. |
| `reopen` | A closed project. A **merged** temp is refused. A real project is refused if an open real project took its name meanwhile. | Offered at ingest again. |

**Requirement re-check on merge.** The database stores each clip's frame rate, width and
height, but not its codec. So a merge checks frame rate and resolution, and does not check
GOP. Approve needs no re-check: the mags were checked at ingest against the same project.

**Server magcards.** After the transaction commits, the cards of the affected mags are
rewritten from the database (`reconcile::rewrite_from_db`):
- the previous card is backed up in `.magvault/magcard.<stamp>.backup`;
- keys the database does not manage are kept;
- `project_requirements` and `project_notes` are dropped once the project is real (they only
  describe a new temp).

If a rewrite fails, it is logged with the hint `magvault reconcile <folder>`. The database
stays the authority.

### A merged temp is followed

A client may still hold a mag that names a temp the producer has merged, for example
dumped offline before the merge.
- **On upload,** serve finds the temp's merge line in `project_log` and commits the mag
  into the real project. It rewrites the uploaded card's `project_uuid`, `project_name` and
  `project_kind`, and the mag gets its 320p job.
- **Closed target.** If the real project the temp went into is now closed, the upload is
  refused as before ("closed projects do not receive new mags").
- **Reading the merge line.** The target UUID is read from the last `"] by "` in the line,
  so a project name with brackets cannot confuse it. This keeps the merge record in
  `project_log` (PLAN.md "Phase 2 schema") with no new column.

### Assignment pull-back (client)

- **What the server publishes.** `results/assignments.txt` has one line per mag:
  `mag_uuid | project_uuid | project_name | kind`. The gate serves it with the new verb
  `assignments`. serve rewrites the file on every loop, only when it changed. It also
  writes it after each commit and **before** writing "committed", so a client that syncs
  sees the mapping for the mag it just uploaded.
- **What the client does.** At the end of every `magvault sync` (CLI, and `y` in the TUI),
  the client fetches the mapping and caches it as `<config>/assignments.cache`. It then
  rewrites the cards whose project differs:
  - in local staging;
  - on every mounted field-set drive (master and slave).
- **What changes.** Only `project_uuid`, `project_name` and `project_kind` (and the new-temp
  keys are dropped). The previous card is backed up in `.magvault/`. The folder name and
  the media do not change.
- **Output.** Each rewrite prints `assigned <folder> now in project <name> (<place>; card
  rewritten)` and is logged INFO `sync`.
- **Not mounted.** A set that is not mounted keeps its old cards until it is mounted for a
  sync (PLAN.md: "until the set is seen, drives may still say (T)"). The "assigned, drives
  not updated" note in `magvault staging` / `cards` is **not built yet** (see gaps).

### Server `magvault ui`

The server now has a TUI (it used to say "comes in Phase 2").

- **Dashboard (landing).** Read-only:
  - serve state;
  - project counts: open real, temp, closed;
  - how many mags are waiting in temps;
  - queued 320p jobs.

  Menu: `m` Project manager. The full server dashboard, the Encoder and the Key manager
  come in later slices.
- **Project manager.**
  - **List.** Open real projects, then temp projects ("waiting for a producer"), then
    closed ones, each with requirements and mag count.
  - **Details.** Kind, requirements, mags, notes, created and approved, the UUID with `d`,
    and the last 8 project log lines.
  - **Keys.** These letters are not in PLAN.md's tables; they were chosen so they do not
    collide with the shared keys:

    | Key | Action |
    |---|---|
    | `n` | new real project (form: name, frame rate, resolution, GOP, notes) |
    | `e` | edit name and requirements; sends `rename` and / or `requirements` |
    | `a` | approve a temp (form: name) |
    | `m` | merge a temp (pick the real project, then confirm) |
    | `c` | close / reopen (asks first) |
    | `r` | refresh |
    | `d` | details |
    | `Esc` | dashboard |
    | `F1` | help |

  - **Asks first.** Merge and close / reopen show what will happen and need `y`. The forms
    send on Enter.
  - **The answer.** It shows on the bottom line; the lists refresh.
  - **One request at a time.** While a request waits for serve, a new action says so.
- **Who sees what.** The database is opened **read-only** for everyone. The header shows
  "producer" when the account is not the one serve runs as, otherwise "admin" (it said
  "producer (read-only)" until the Logging screen, where the producer's edits go to serve
  as requests like every other change). In this slice the admin sees the same screens. Nothing is written to the local
  log from the server TUI, because the producer cannot write it. serve logs every request.
- **Size.** Both screens fit 120x36 (the key line is 111 characters). Smaller terminals get
  the resize message.

### Server CLI

`magvault projects` on the server lists open projects, with `· from the field` after those that wait; `--all` adds
closed ones with "· closed". The database is opened read-only, so `magvault-producer` can
run it. `magvault project-log` is read-only too. The actions (each waits for serve's
answer; `--wait <s>`):

```
magvault projects create <name> [--require-fps <n>] [--require-resolution <r>] [--require-gop <g>] [--notes <text>]
magvault projects merge <project> --into <project>
magvault projects approve <project> [--name <new name>]
magvault projects rename <project> --name <new name>
magvault projects requirements <project> [--require-fps <n>] [--require-resolution <r>] [--require-gop <g>]
magvault projects close <project>
magvault projects reopen <project>
```

- A project is named by UUID or exact name.
- When a name is used by several projects of which exactly one is open, that one is
  meant. Otherwise the UUID is asked for.
- `requirements` keeps the values not given: `--require-fps 25` on a project that requires
  50 fps · HD gives 25 fps · HD.

### Server setup for the producer (admin, once)

Tested on the alpha server (2026-12-02, `docs/tests/phase2-slice2-project-manager-8f053b3-20261202.md`).
Fill in your own paths:

| Placeholder | What it is | On the alpha server |
|---|---|---|
| `<config>` | the config directory (the one `/etc/magvault/config-dir` points to) | `/home/magvault/config` |
| `<home>` | the folder above it, if it is closed to others | `/home/magvault` (mode 0750) |
| `<db>` | the `db` root from `path.conf` | `/srv/magvault/db` |
| `<event_folder>` | the `event_folder` root | `/srv/magvault/event_folder` |

```
# 1. Account and group; magvault joins the group (serve must read the producer's requests)
sudo groupadd magvault-producer
sudo useradd -m -g magvault-producer -s /bin/bash magvault-producer
sudo usermod -aG magvault-producer magvault

# 2. Config: the producer must reach and read it
#    The producer finds the config through /etc/magvault/config-dir; write it when it is
#    missing (magvault itself may only have ~magvault/.config/magvault/config-dir):
sudo mkdir -p /etc/magvault && [ -s /etc/magvault/config-dir ] || echo <config> | sudo tee /etc/magvault/config-dir
sudo chgrp -R magvault-producer /etc/magvault && sudo chmod -R g+rX /etc/magvault   # the pointer file
sudo chgrp -R magvault-producer <config> && sudo chmod -R g+rX <config>             # the real config
sudo setfacl -m g:magvault-producer:x <home>    # pass through a closed home (0750); x only, no listing
#    (needs the acl package; skip this line when the config is not under a closed folder)

# 3. Database: read-only for the group (rollback journal; the group needs the folder too)
sudo chgrp magvault-producer <db> <db>/magvault.sqlite
sudo chmod 2750 <db> && sudo chmod 0640 <db>/magvault.sqlite
#    This closes the database to every other account. Another read-only observer (a test
#    runner, a monitoring account) needs its own read-only ACL, never the producer group:
#    sudo setfacl -m u:<observer>:rx <db> && sudo setfacl -m u:<observer>:r <db>/magvault.sqlite

#    serve closes the log folder to other accounts at its start and gives it the database
#    folder's group, so do this step before serve starts again. An observer of the logs needs
#    an ACL of its own too: sudo setfacl -m u:<observer>:rx <logs>

# 4. Producer spool and results (serve creates them on its first start)
sudo chgrp magvault-producer <event_folder>/inbox/producer <event_folder>/answers/producer
# serve sets the modes itself at start (docs/sop/event-folder.md).
#    every folder above <event_folder> must let the group pass through (x); 0755 already does

# 5. Restart serve: it only gets the new group membership when it starts again
sudo systemctl restart magvault-serve     # or stop and start `magvault serve` however it runs
```

**Restart serve after step 1. This is required.** A running process keeps the groups it
started with. Until serve is restarted it cannot read the producer's request files (mode
0660, group `magvault-producer`). It then refuses every request with `refused: bad request:
not a magvault-request/1 file` and writes no log line, which hides the real cause (it could
not read the file).

Check, as the producer: `sudo -u magvault-producer -i`, then:
- `magvault projects` lists projects (the config and the database are readable);
- `magvault ui` shows "producer (read-only)" and serve's heartbeat.

**No login credential is set by these commands.** `useradd` creates the account locked: no
password and no SSH key (`passwd -S magvault-producer` shows `L`). Until the admin adds
one, the producer works through `sudo -u magvault-producer -i` from an admin account, as in
the hardware test. For a real producer login over SSH, add the producer's public key to
`~magvault-producer/.ssh/authorized_keys` (or set a password, if sshd allows passwords).
This is an ordinary login, not the client gate. A producer **key** for the client Job card
is slice 3.

### Real projects in the tests

The `mkreal` SQL stand-in from slice 1 is gone. Real projects in both e2e scripts are now
created through serve.
- **Phase 0:** `mkreal` starts serve just for the request, then stops it. The
  incoming-is-clean checks ignore serve's own spool folders (`.clients`, `.results`,
  `.producer`, `.producer-results`).
- **Phase 1:** `ms projects create …` with serve running.

Projects that had no requirements before now have one, because FPS is required: Field,
YesTest, Fx6Test and Night get 25 fps; ACME and "Interrupt tests" get 24 fps.

### USB fixes from the real-USB slave check (`4c89dfa`)

- **Slave-step Esc is logged.**
  - **Bug:** Esc on the Prepare confirmation went back to the list without a log line, at
    both steps.
  - **Fix:** every Esc in Prepare is now logged to the daily log as INFO `usb`.
    - On the slave confirmation: "prepare slave of <SET> cancelled at the confirmation;
      master already prepared, slave not written".
    - On the slave list: "slave step cancelled; master of <SET> already prepared, set not
      usable until a slave is prepared".
    - On the master step: "prepare master cancelled at the confirmation; nothing written",
      or "prepare cancelled; nothing written".
- **Set roles in `usb status` and the TUI.**
  - **Bug:** both said "master + slave" for a set with one drive.
  - **Fix:** they now say what is mounted: "master + slave", "master only" or "slave only".
  - **Why a set is not usable.**

    | Set | Reason |
    |---|---|
    | An empty master with no slave | NOT USABLE: slave not prepared (or not connected) |
    | The same, when `usb status` sees the set's slave drive plugged in but not mounted | slave not mounted |
    | A master that holds mags (a slave must exist, since mags only go to complete sets) | slave not mounted |

  - `usb status` suggests preparing the slave. The hardware case reads `USB set RETEST1 ·
    master only · 320.1 GB · NOT USABLE: slave not prepared (or not connected)`.

### Tests

- **Unit tests:** 93 (was 83). New tests cover:
  - Project manager requests (round trip, validation) and results;
  - the merge record lookup, including a name with brackets;
  - the account from a uid;
  - card pull-back (only project keys, backup, once);
  - the server TUI (dashboard, list, create form, merge / approve / edit / close, answers,
    busy);
  - the Prepare Esc log at both steps;
  - set roles.
- **Phase 0 e2e:** passes (39 checks). Real projects are created through serve.
- **Phase 1 e2e:** passes (106 checks). New checks:
  - create (FPS required, name in use, logged with the account);
  - requirements; close / reopen; `--all`;
  - the refusals come from serve and are logged;
  - approve (rename, 320p job, card, reconcile);
  - merge (mags, jobs, both logs, cards, reconcile; a merged temp is not reopened);
  - client pull-back on sync (once, logged);
  - an upload naming a merged temp goes to the real project;
  - rename;
  - the Project manager TUI through the keyboard bot (create, approve);
  - "master only" status;
  - the slave-step Esc in the daily log.

### Not in this slice / gaps

- **No real second account in the e2e.** The producer account itself (read-only database,
  group permissions, SSH login) is not exercised in the e2e; every check runs as one user.
  The read-only open and the spool path are the same code; the permissions need the
  hardware test (setup above).
- **"Assigned, drives not updated."** The client does not yet show this for a set that is
  not mounted. Its cards update on the next sync with the set mounted.
- **Merge into a closed project.** Uploads that name a temp merged into a now-closed project
  are refused, which is the closed-project rule.
- **Slices 3–6.** The Job card and the producer key are slice 3. The encoder that runs the
  queued 320p jobs is slice 4 (done, see below). The full server dashboard and telemetry are slice 5. The Key
  manager is slice 6.

### Hardware test of `8f053b3` (2026-12-02)

Report: `docs/tests/phase2-slice2-project-manager-8f053b3-20261202.md`. The producer TUI,
the CLI and client pull-back passed. Two gaps were fixed:

1. **Phase 1 e2e race (test only).** The script waited for serve's heartbeat in the
   clients' `.results/`, but `projects create` checks the copy serve writes just after it
   in `.producer-results/`. Once, the create ran in between ("serve down: not running …
   FAIL create real project Field").
   - **Phase 1 e2e:** `wait_serve` now waits for both heartbeat files to say `alive`, after
     the first start and after the restart. It fails clearly if either is missing.
   - **Phase 0 e2e:** `mkreal` waits for the producer's copy.
   - The app is unchanged.
2. **Producer setup docs.** The section above now covers what the hardware test had to do
   by hand:
   - the config under a closed home (group read on the config, ACL `g:magvault-producer:x`
     on the home);
   - the required serve restart, and the misleading refusal you see without it;
   - the fact that the account has no password or SSH key after the setup commands.

**Noted, not changed in this round:**
- A card that serve rewrites (merge, approve, rename) is written by `magvault` with its
  default mode. An uploaded card owned by `magvaultclient` with mode 0660 becomes
  `magvault` 0644.
- The card rewrite keeps only the newest backup (`.magvault/magcard.<stamp>.backup`, the
  reconcile rule). A mag changed twice no longer has its original card. The database and
  `project_log` still record every change.
- A request serve cannot read is reported as "bad request: not a magvault-request/1 file",
  with no log line. Telling the reader apart (permission denied) would be an app change.

## Slice 3: Producer key and Job card

PLAN.md "Job card (client) — Phase 2", "Producer key", "User model".

### What the operator sees

- **Job card** (client TUI, dashboard `j`; CLI `magvault jobcard`).
  - Pick an open project (real, temp on the server, or local temp) and see its fixed values:
    frame rate, resolution, GOP. A value that is not set shows as "any".
  - A project with no requirements says "No requirements set: the producer has not filled
    in this Job card".
  - A line explains that a card that does not meet the values is a warning at ingest,
    logged to the project.
- **The key's role** shows on the screen:
  - "producer · e changes the Job card of an open project";
  - "read-only";
  - "not known yet" (never connected).

  The client asks the gate (`role`) on every refresh and caches the answer in
  `<config>/role.cache`.
- **Read-only for normal keys.** `e` says "Only a producer key can change the Job card. This
  key is read-only for it."

### A producer key changes it

- **What can change.** Only the **requirements** of an **open project that is on the
  server**, real or temp (PLAN.md: "the client Job card only sets values on an existing
  open project"). It never creates a project and never touches anything else.
- **Values.** The frame rate stays required. Values not given are kept: `magvault jobcard
  Field --require-resolution HD` on a 25 fps project gives 25 fps · HD. The TUI form has
  frame rate, resolution and GOP.
- **Same rule as the Project manager.** Later ingests are checked against the new values;
  mags already in are not rewritten.
- **Local temps** (not on the server yet) are changed with `projects edit` or Ingest `e`, as
  in slice 1. The Job card says so.
- **Only online.** Offline, `e` says the server is not reachable.

### Path: gate → serve (one write path)

1. `magvault jobcard <project> --require-…` (or Enter in the TUI form) calls the gate verb
   `jobcard <project-uuid> fps=25 res=HD gop=intra`.
2. **The gate checks the key label** (PLAN.md "The gate checks the key label") against
   `<results>/producers.txt`. A normal key is refused at once, and nothing is written. The
   gate also refuses a request with no frame rate, or when serve is down ("nothing was
   sent").
3. The gate writes a request (`projects::Request`, action `requirements`) into **this
   client's own spool**: `<spool>/<label>/jobcard/<id>.req`. It then waits up to 30 s for
   the answer at `<results>/<label>/jobcard-<id>.result` and prints it.
4. **serve checks again and applies.**
   - It takes the label from the **spool folder**, not from the request, and re-checks that
     it is a producer key.
   - It accepts only `requirements`.
   - It applies the change exactly like the Project manager's `requirements` action (open
     project, a rate that is set is not dropped, one transaction), as the account **"client key <label>"**.
   - A request a client forges into its spool with rsync is therefore refused the same way.
5. **Logged with the key label** (PLAN.md "Job card edits are logged with that label"):
   - server log `INFO project Job card by client key dit-a: Field now requires 25 fps · HD`;
   - the project log "Requirements changed from 25 fps to 25 fps · HD by client key dit-a;
     later ingests …";
   - refusals by serve: `WARN project Job card by client key dit-a refused: …`;
   - refusals by the gate (normal key, no frame rate, serve down; nothing reaches serve):
     queued by the gate for the server log, `WARN client dit-a  Job card by client key
     dit-a refused: … (project Field)`;
   - client log, the same line from the CLI and the TUI: `INFO project Job card of Field:
     <serve's message>`, or `WARN project Job card of Field not changed: <why>`. A normal
     key's `e` in the TUI is refused on the client (nothing is sent) and logged there.

### Marking a producer key (until the Key manager, slice 6)

PLAN.md says a key is marked `producer: yes` in the Key module, which is the slice 6 Key
manager. Until then, the flag is **one server setting** in `magvault.conf`:

```
producer_keys: dit-a, prod-laptop
```

- The labels are gate labels (`--client <label>` in the key's forced command).
- serve reads the setting **fresh on every loop**, so adding or removing a key takes effect
  within about 2 s, **without a restart**.
- serve publishes it for the gate as `<results>/producers.txt` (mode 0640, in the clients'
  results folder, which the gate can read).
- Slice 6 moves the flag into the managed keys file. This setting is then read once as
  the starting point.
- This is not sudo. It gives no server login, no Project manager and no root helper (PLAN.md
  "This is not sudo").

### Gate verbs added

| Verb | Answer |
|---|---|
| `role` | `producer` or `operator` |
| `jobcard <project-uuid> fps=N [res=…] [gop=…]` | `ok <message>`, or an error: not a producer key, no frame rate, serve down, refused by serve: … |

### Tests

- **Unit tests:** 94. New: the Job card TUI covers:
  - the menu entry `j`;
  - the card values and "any";
  - read-only for a normal key;
  - a local temp sent to Ingest;
  - the producer form (frame rate change, "nothing changed", FPS required);
  - sending, and refusal while a change is on its way;
  - serve's refusal shown;
  - offline.
- **Phase 0 e2e:** passes (39 checks).
- **Phase 1 e2e:** passes (115 checks, was 106). New checks:
  - `jobcard` list and card;
  - a normal key refused by the gate with nothing written;
  - a forged request in the spool refused by serve and logged;
  - `producer_keys` taking effect without a restart;
  - a producer change applied with the frame rate kept;
  - logged with the key label on the server, in the project log and on the client;
  - no frame rate refused; an unknown project UUID refused;
  - a local temp sent to `projects edit`;
  - another label refused;
  - the Job card TUI through the keyboard bot;
  - a closed project refused by serve.

### Not in this slice

- **Key management.** Generating, accepting and revoking keys, the managed keys file with
  `producer: yes`, and AuthorizedKeysCommand are slice 6. Keys are still the hand-written
  forced-command lines from Phase 1.
- **Notes.** The Job card shows and changes requirements only, which is what PLAN.md lists
  ("frame rate, resolution, GOP"). Project notes stay in the Project manager.

### Fixes after the hardware test of `c044c85` (2026-12-02)

Report: `docs/tests/phase2-slice3-jobcard-c044c85-20261202.md`. Every step passed. These
three small surprises are fixed; nothing else changed.

1. **`error:` printed twice.**
   - **Bug:** a refusal printed "error: error: the key the field client is not a producer key…". The
     gate's error line ("error: …") came back inside the client's own error.
   - **Fix:** `Transport::jobcard` keeps only the reason, so the CLI prints `error:` once and
     the TUI shows the plain reason. Other gate verbs are unchanged.
2. **A normal key's refusal was not logged.**
   - **Bug:** the gate refused before anything reached serve, so no log had it.
   - **Fix:** the gate now queues every Job card refusal of its own (normal key, no frame
     rate, serve down, bad UUID) for the server log, through the existing client-line
     channel. serve writes it as `WARN client <label>  Job card by client key <label>
     refused: <why> (project <name>)`.
   - The client also logs the refusal: `WARN project Job card of <project> not changed:
     <why>`.
   - A normal key's `e` in the TUI is refused on the client (no request) and logged in the
     client log.
   - Refusals by serve (closed project, forged request) are logged as before, as `WARN
     project …`. They are not in the project log; only applied changes are.
3. **CLI and TUI client log lines differed.**
   - **Bug:** the CLI wrote "Job card of Field: …"; the TUI wrote "Job card: …", without the
     project.
   - **Fix:** both now use one function (`tui::jobcard_log_line`) and the clearer form:
     `Job card of <project>: <serve's message>`, or `Job card of <project> not changed: <why>`.

The Phase 1 e2e now checks all three:
- `error:` appears once;
- the normal-key refusal is in the client and server logs, also for a second key;
- the TUI success line matches the CLI's.

Results: 94 unit tests; Phase 0 e2e 39 checks; Phase 1 e2e 115 checks.

## Slice 4: Encoder

PLAN.md "Encoder module", "Encoder backend", "Encoder profiles", "Proxies", "Phase 2
decisions". HQ proxies, the full dashboard and telemetry (slice 5) and the Profile Editor
(Phase 5) are not in this slice.

### The worker (inside `serve`)

- `magvault serve` starts the encoder worker in **its own thread** with its own database
  connection. `serve --once` does not start it.
- **One job at a time.** The next job is the queued one with the highest priority, then the
  oldest (`ORDER BY priority DESC, created_at, id`).
- **A job left running** by a stopped serve goes back to the queue at the next start. Clips
  already done stay done. Ctrl-C on serve stops the running ffmpeg and queues the job again
  ("stopped with serve; queued again"). ffmpeg runs in its own process group, so a Ctrl-C on
  serve's terminal does not reach it directly and fail the clip.
- **ffmpeg** is found like ffprobe: on PATH, else `ffmpeg:` in magvault.conf, else
  /usr/bin, /usr/local/bin, /snap/bin. Without it serve prints a WARNING at start, the log
  gets one WARN, and jobs stay queued until it is installed.
- **Queue pause** is stored in the database (`meta.encoder_paused`), so it survives a serve
  restart. Pause lets a running job finish; no new job starts.

### Proxy rules (320p jobs)

| Rule | How |
|---|---|
| Height 320, aspect kept | CPU: `scale=w=round(dar*320/2)*2:h=320`. GPU: `scale_vaapi=w=<W>:h=320`, with W computed from the shape the source is shown in (its pixels need not be square: HDV's 1440x1080 is 16:9) and rounded to an even number (720×576 → 400×320, 320×180 → 568×320). |
| Exact frame rate | `fps=<the clip's rate>` after the deinterlacing and before the scaling, then `-fps_mode cfr -r <the clip's rate>`: constant, so frame *N* is at *N*/fps. A frame is repeated only where the source has a gap or its picture starts later than its sound, with a WARN that gives both counts (PLAN.md D58). The e2e checks the frame rate and the frame count. |
| A keyframe every second | `-g <the rate, rounded up>`, closed groups (`open-gop=0` for x265, `-idr_interval 0` for VAAPI). |
| Colour tags | The source's matrix, primaries and transfer, BT.709 where it has none. The range is always limited, as the pixels are. |
| No audio downmix | Every channel is a mono stream of its own, in the source's order (`asplit` and `pan`, PLAN.md D54; the e2e encodes a mono + 4-channel clip into 5 streams). |
| Timecode | The source's start timecode, `-timecode`; none when it has none. |
| 8-bit 4:2:0 | CPU: `format=yuv420p`. GPU: decoded on the card, `scale_vaapi=…:format=nv12`; a format the card cannot decode: `scale=out_range=tv,format=nv12,hwupload,scale_vaapi=…:format=nv12` (PLAN.md "Encoder backend"). |
| Interlaced | Deinterlaced one frame per frame before scaling: `deinterlace_vaapi=mode=bob:rate=frame` when the card decodes (bob holds no reference frames back, so no frame is lost at the ends), `bwdif=mode=send_frame` on the CPU paths. 1080i25 gives a 25p proxy with the same frame count; the clip's rate is stored as `25/1i` and shown as `25i`. |
| Output | `proxies/db/<mag folder>/<relative path>.mp4`: the original file name with `.mp4` added (`C0001.MP4` → `C0001.MP4.mp4`), so `A.MOV` and `A.MXF` never collide. Written as `.<name>.partial`, then renamed. |
| Database | `clips.proxy_status` becomes `ready` or `failed`; `encoder_job_clips` keeps each clip's status and error. |

### GPU and CPU (`magvault.conf`)

```
encoder: gpu                          # gpu | cpu (default gpu)
default_profile_320p: default-320p    # CPU (libx264)
default_profile_320p_gpu: default-320p-gpu
vaapi_device: /dev/dri/renderD128
# ffmpeg: /usr/bin/ffmpeg             # only if ffmpeg is not on PATH
```

- `init` installs `default-320p-gpu.enc` (h264_vaapi, `rate_control: qp`, `qp: 26`, aac
  128k, mp4) and writes these keys into a new server magvault.conf. An existing
  magvault.conf without them gets the defaults above.
- **Device not usable at start** (missing, or no read/write permission): 320p jobs use the
  CPU profile, with **one** WARN: "GPU not used, 320p jobs run on the CPU profile
  default-320p: /dev/dri/renderD128: … (is magvault in group render? check with vainfo)".
- **Each clip, GPU first:** decoded, scaled and encoded on the card. If that fails, the clip
  is decoded on the CPU and still scaled and encoded on the GPU. The card is tried once per
  video format while serve runs: INFO "the GPU cannot decode <codec> <profile> (<clip> in
  <mag>: <ffmpeg's error>); <format> clips are decoded on the CPU, still scaled and encoded
  on the GPU, until serve restarts", and later clips of that format, in any job, go straight
  to CPU decoding. If that fails too, that clip alone runs on the CPU profile: WARN "<clip>
  failed on the GPU (<error>); it runs on the CPU profile default-320p". The job keeps the
  GPU profile.
- **Device cannot be opened during a job:** WARN "GPU not usable (<error>); the rest of the
  job runs on the CPU profile default-320p", and the job is recorded with the CPU profile.
  Clips already done on the GPU are kept. The next job tries the GPU again.
- The job's end line names the fallbacks: "done: 12 clip(s) on the GPU (default-320p-gpu) in
  310 s; fell back: 4 decoded on the CPU, 1 on the CPU profile default-320p".
- **CPU failure:** the clip fails with the CPU error. The job finishes its other clips, then
  is `failed` with "N of T clip(s) failed; first: <clip>: ffmpeg exit <n>: <first error
  line>".
- `encoder: cpu`: always the CPU profile, no WARN.

### Encoder profiles

- `rate_control: crf | bitrate | qp`, each with its matching value (`crf: 23`, `bitrate: 8M`,
  `qp: 26`).
- A proxy (`type: 320p` or `hq`): `codec: libx264 | h264_vaapi`, `audio_codec: aac`,
  `container: mp4`, and nothing else; `crf` is 1 to 51. Every proxy is 8-bit 4:2:0 (PLAN.md D82).
- A file for people (`type: custom`): any encoder of the installed ffmpeg. `rate_control` may
  be left out: the encoder's own quality, as ProRes has it. H.264 and H.265 stay 8-bit 4:2:0;
  another encoder takes the format nearest the source.
- `qp` is for VAAPI profiles only (`-rc_mode CQP -qp N`). A VAAPI profile (codec ending in
  `_vaapi`) that sets `crf` or `preset` is refused when profiles load (PLAN.md).
- Values are limited to letters, digits and `_ . -`. `container: mp4 | mov | mkv
  | mxf | webm`.
- A profile that fails to load is never used. An ad-hoc job naming it is refused; a queued
  job whose profile went bad fails with "bad profile".

### Queue actions (admin only)

| Action | CLI | TUI | Rule |
|---|---|---|---|
| Pause / resume | `encoder pause` / `resume` | `p` | |
| Retry | `encoder retry <job>` | `R` (asks first; was `r` until 21 December 2026) | A failed or cancelled job. Clips already done are kept. |
| Cancel | `encoder cancel <job>` | `c` (confirm `y`) | Waiting: cancelled at once. Running: the running clip's ffmpeg is stopped within about a second; done clips stay. |
| Re-queue | `encoder requeue <job>` | `u` (confirm `y`) | A done, failed or cancelled job. Every clip is encoded again. |
| Priority | `encoder priority <job> <n>` | `+` / `-` | -9 to 9 (0 normal), a waiting or running job. |
| New ad-hoc job | `encoder new <mag> --profile <id> [--file <rel>]...` | `n` | See below. |

- `<job>` is the first 8 (at least 4) characters of the job UUID, as `encoder status`
  shows them.
- **Every action is a request that serve applies** (the producer spool, as the Project
  manager), in one transaction, logged as `INFO encoder <action> by <account>: <message>`.
- **Admin only.** serve accepts an encoder request only when the request file is owned by
  the account serve runs as (`magvault`). A request from the producer
  (`magvault-producer`) is refused: "Encoder actions are for the admin (the account serve
  runs as); the producer has the Project manager only", logged `WARN encoder` with that
  whole reason. The producer's dashboard does not offer `t`; `t` explains why and sends an
  `encoder-open` request, so serve refuses and logs the attempt too.
- **Client keys never reach the Encoder** (producer key or not). `magvault encoder` on a
  client config is refused and logged in the client log; `encoder …` or `magvault encoder
  …` through the SSH gate is refused and queued for the server log (`WARN client <label>
  Encoder by client [producer] key <label> refused: … (command: …)`).

### Ad-hoc jobs (`custom_encode/`)

1. **Mag:** any online mag with clips in a **real** project (folder or UUID on the CLI). The
   TUI lists them newest first with their project. serve refuses a mag of a project from the
   field ("jobs by hand are for mags of approved projects"), as 320p jobs are only queued for real projects.
2. **Files or whole mag:** `--file` per clip (relative path, as the mag stores it), or none
   for the whole mag. In the TUI: a "whole mag" row and one row per clip; Space toggles, `a`
   all, `x` none.
3. **Profile:** any valid encoder profile.
4. **Destination is fixed:** `custom_encode/<mag folder>/<profile id>/<relative
   path>.<container>`.

Ad-hoc output is not a proxy: `clips.proxy_status` is not changed, and nothing is linked or
logged as an asset (PLAN.md "Pure encoder output").

### Server TUI: Encoder (`t`)

- **Queue pane:** Active (progress bar, clips done of total, "cancelling"), Waiting
  (priority, clips), Failed (the reason in red), Finished (latest). The title says running or
  PAUSED and the queue depth.
- **Right pane:** the selected job (mag, project, profile, clips, status, priority, output
  folder; `d` adds the UUID); the backend line (what the running serve uses, see below);
  the default profiles; the proxy rules.
- The cursor stays on the selected job when the queue re-sorts (after `+` / `-`).
- Keys as in the table above, plus `e` ("The Profile Editor comes in Phase 5"), F1 help and
  Esc. The screen refreshes every 2 s.
- The dashboard's Encoder line shows the queued count, PAUSED, and the running job's
  progress.

### Server setup (admin, once per server)

```
sudo usermod -aG render magvault     # VAAPI render device access
sudo apt install vainfo
sudo -u magvault vainfo --display drm --device /dev/dri/renderD128   # must list VAEntrypointEncSlice for H264
ffmpeg -hide_banner -encoders | grep h264_vaapi
```

Restart serve after the group change (a running process keeps its old groups). `magvault
encoder status` then shows `encoder  GPU · default-320p-gpu · /dev/dri/renderD128`. If it
says `CPU … (GPU not usable: …)`, the reason is the device check.

serve reads the encoder settings at start. `encoder status` (and the TUI) show **what the
running serve uses**, recorded by serve itself; a later change to magvault.conf is shown as
"magvault.conf changed since serve started (…); restart serve to use it". Without serve,
status says "serve is not running; from magvault.conf: …".

Existing installs: run `magvault init --config <config dir>` again (for the server:
`magvault init --config /home/magvault/config`; it only fills in what is missing) to install
`default-320p-gpu.enc`. The new magvault.conf keys are optional; the defaults apply without
them.

### Tests

- **Unit tests:** ffmpeg arguments for the CPU and VAAPI profiles (scale, even width,
  frame rate, keyframes, colour, one stream per channel, `-rc_mode CQP`), output names, profile rules (`qp`,
  VAAPI with `crf`/`preset` refused), the Encoder TUI (admin only, queue panes, refusals,
  priority, cancel / re-queue confirmations, pause, the new-job steps).
- **Phase 1 e2e,** "Encoder" section (real CPU encodes, checked with ffprobe):
  - the queue is paused right after serve starts, so earlier checks of queued jobs do not
    race the worker; `encoder status` shows PAUSED and the backend (CPU and why here; GPU
    on a machine with a usable render device);
  - a 50 fps, 720×576 card with a mono and a 4-channel audio stream, plus a 25 fps clip:
    priority 9 runs first; height 320, width 400 / 568, exact fps and frame count, audio
    1 + 4 channels, `<name>.mp4`, no temp file left, `proxy_status` ready, logged;
  - one WARN for a GPU that is not usable;
  - an ad-hoc job with a broken profile fails with ffmpeg's reason (status, log); fixed
    profile + retry → `custom_encode/<mag>/<profile>/`, proxies untouched;
  - priority ordering, cancel a waiting job, re-queue cancelled and done jobs, clear
    refusals (done job retried, priority out of range, unknown job, file not in the mag,
    unknown profile);
  - a request owned by another account is refused as not admin (run as root);
  - GPU → CPU: serve restarted with a stand-in ffmpeg that fails every `h264_vaapi` encode
    and `vaapi_device: /dev/null`; the 320p job logs the WARN and is done on the CPU;
  - cancel a running job: the stand-in is slowed; ffmpeg's whole process group stops in
    seconds and the temp file is removed;
  - the Encoder TUI through the keyboard bot: `t`, pause / resume, a new ad-hoc job.
- **Real VAAPI** is not available in this build environment. It is for the hardware test on
  The alpha server (below).

Results: 102 unit tests (was 94); Phase 0 e2e 39 checks; Phase 1 e2e 129 checks (was 115),
run as root.

### Hardware test on the alpha server (VAAPI)

1. Server setup above; `encoder status` shows GPU.
2. Ingest a real card into a real project; watch `t` in `magvault ui`: progress, then done.
   The log says "started: N clip(s), GPU profile default-320p-gpu".
3. `ffprobe` a proxy: h264, height 320, the source's frame rate, every audio stream.
4. Run the Phase 1 e2e there as root: with a usable render device the 320p checks run on
   the GPU.
5. Remove magvault from group render (or set `vaapi_device: /dev/dri/none`), restart serve:
   one WARN, jobs on the CPU.

### Fixes after the hardware test of `5d6f535` (2026-12-03)

Report: `docs/tests/phase2-slice4-encoder-5d6f535-20261203.md`. Every step passed on
The alpha server's GPU (Radeon PRO WX 2100). Encode behaviour and the VAAPI path are unchanged.

1. **The TUI cursor followed the row, not the job.**
   - **Bug:** `+` re-sorted the queue, the cursor stayed on the row, and a second `+` raised
     another job.
   - **Fix:** after every refresh the cursor goes back to the selected job (by UUID), as the
     Project manager does for projects.
2. **Encoder refusals were not logged on every route.**
   - Client config (`magvault encoder …` on the field client): logged in the client log, `WARN
     encoder encoder pause refused: the Encoder is on the server, for the admin; client keys
     (producer or not) cannot use it (this config directory is a client)`.
   - SSH gate (`encoder …` / `magvault encoder …`): the gate queues `Encoder by client
     [producer] key <label> refused: … (command: …)` for the server log, as for Job card
     refusals. The caller sees "command refused by the Magvault gate: the Encoder is on the
     server, for the admin".
   - serve (the producer account): the log line now has the whole reason.
   - The producer's `t` in the server TUI now goes through serve (`encoder-open`), so it is
     refused and logged too; its popup is titled "Encoder".
3. **The ad-hoc picker offered temp-project mags.** It lists real-project mags only, and
   serve refuses a temp-project mag from the CLI.
4. **`encoder status` worked the backend out from the config file, as the caller.** It
   showed GPU while serve was still on the CPU, and "Permission denied" for the producer.
   Now serve records its backend (at start, before its heartbeat, and for every job) and
   status shows that, with a note when magvault.conf has changed since serve started.
5. **A cancelled job left empty folders.** After a clip that was not encoded (cancelled,
   failed, stopped), its empty output folders are removed up to `custom_encode/` (or
   `proxies/db/`); folders with output are kept.

The e2e checks each of these (the cursor with the keyboard bot: `+` twice on one job across a
re-sort).

Not changed (noted in the report): the ad-hoc confirm popup can push its button out of view
with a long destination (`y` still works); finished rows name the job's profile, not the
backend that ran it; the ffmpeg exit code text for a bad device.

Results: 104 unit tests (was 102); Phase 0 e2e 39 checks; Phase 1 e2e 135 checks as root
without a usable GPU (was 129; one fewer with a usable render device).

### Not in this slice

- HQ proxies (`proxies/hq/`, type `hq`): the worker would run them, but nothing queues them
  yet.
- The mag filter by project in the new-job screen (the list shows each mag's project).
- Telemetry and the full dashboard (slice 5); the Profile Editor (Phase 5; edit the `.enc`
  files, serve reads them for every job).
- A test for "ffmpeg missing": the worker branch is simple, but the e2e cannot hide the
  standard install paths.
