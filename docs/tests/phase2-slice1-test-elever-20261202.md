# Phase 2 Slice 1 test on elever (server) + rafiki (client) — 2 Dec 2026

Tested 15:50–16:10 SAST (UTC+2). Report only; no code changed, nothing pushed, this file uncommitted.

## Commit tested
- **elever**: `/home/magvault/magvault` pulled fast-forward 3376318 → **0faf4bb762d4** ("Phase 2 slice 1: schema 3 and temp projects"). Built there; installed `/usr/local/bin/magvault` (sha256 35689d80…) and `/usr/lib/magvault/magvault-helper` (84ddbcf3…), root:root 0755 as before.
- **rafiki**: no git checkout or Rust toolchain on rafiki (no git, gcc, cargo, libsqlite3-dev). Nothing to `git pull` there. Instead the same 0faf4bb binaries were copied elever→rafiki (host to host) to `~/mvclient-bin/` and `/usr/lib/magvault/magvault-helper`. Checksums match on both hosts. glibc: elever 2.43, rafiki 2.44, so the binary runs on rafiki.
- Backups: elever `/home/magvault/backup-20261202-pre0faf4bb/` (old binaries + sqlite DB), ZFS snapshot `wildraid/magvault/db@pre-0faf4bb`. rafiki `~/mvclient-bin/old-20261202-pre0faf4bb/` (old client, helper) and `~/mvclient/config.bak-20261202-pre0faf4bb/`.

## Results
| # | Section | Result |
|---|---|---|
| 1 | Build + unit tests (server) | **PASS**: release build clean (no warnings), `cargo test` 81 passed, 0 failed |
| 2 | Schema migration | **PASS** (see notes): schema_version 2→3, journal_mode wal→delete, `kind` column added |
| 3 | Phase 0 + Phase 1 e2e | Phase 0 **PASS** (36 ok). Phase 1 **FAIL**: 85/86 ok, last check "TUI prepare" fails (twice, same way) |
| 4 | Temp project (server CLI) | **PASS**, with one wrong log line (see notes) |
| 5 | Client temp projects (CLI) | **PASS** except "temp named like an existing real project": the client refuses it (works as docs/phase2.md says, not as the plan expects) |
| 6 | Client TUI | **PASS** (driven in a pty with tests/tui_pty.py) |
| 7 | Upload path | **PASS** |
| 8 | Negative / edge | **PASS** |

## Notes and evidence

### 2. Migration
- Live DB (`/srv/magvault/db`) had **0 projects** (wiped on 2 Dec for the new ID). Before: `meta schema_version=2`, `journal_mode=wal`. Serve stopped, `magvault projects` run once as magvault, which printed nothing (no projects) and exited 0. After: `schema_version=3`, `journal_mode=delete`, `-wal/-shm` gone, `projects` gains `kind TEXT NOT NULL DEFAULT 'temp' CHECK (kind IN ('temp','real')), approved_at, approved_by`. Serve restarted OK.
- **No migration message** on screen or in the daily log. The only evidence is the DB itself.
- "Existing projects become real" can't be seen on the live DB (it was empty), so it was checked on a copy: the pre-migration backup with two schema-2 projects inserted (one fps=25, one with no requirements), opened with the new binary through a scratch config at `/wildraid/mvtest-20261202/mig`. Result: both projects became `kind=real` with requirements kept, journal switched to `delete`, schema 3.

### 3. e2e
- Run as magvault (Phase 0) and as root (Phase 1) in a clone at `/wildraid/mvtest-20261202/repo` (same commit), so the scratch data stayed on wildraid. Logs: `/wildraid/mvtest-20261202/e2e0.log`, `e2e1-run1.log`, `e2e1.log`.
- Phase 0: "ALL E2E CHECKS PASSED" (3m40s). Real rsync, so injected rsync faults were skipped (expected).
- Phase 1: every check through "TUI: Clean offered once synced…" passes, including all the new temp, no-auto-merge and loop-device Prepare/Clean CLI checks. Fails at the final TUI Prepare bot step:
  `tui_pty: FAIL no selectable row with '/dev/loop10'` … `FAIL TUI prepare`
  Screen: "Prepare USB drive · step 2 of 2 · slave of FIELD-T … The slave must be the same size or larger than the master (100.7 MB) … Refused: the slave (67.1 MB) is smaller than the master (100.7 MB)". The bot's `seek <64 MiB loop>` + Enter prepared the **96 MiB** loop as master, so step 2 has no larger slave.
- Re-checked without writing anything. In a scratch Prepare popup, `seek /dev/loop6` ended with ▶ on `/dev/loop7`, and the confirm text correctly names the drive it will wipe ("ALL DATA ON THIS DRIVE (USB drive · 100.7 MB · /dev/loop7) WILL BE DESTROYED").
- Likely cause: an environment/bot issue, not a proven product bug. Elever has six snap loop devices, listed as "mounted outside /media…" rows that wrap to two lines each, so the list scrolls and the bot overshoots. The first run happened while three of my fixture loops were also mounted; the second run had none and failed the same way. Cleanup worked both times: no leftover mounts or loops, and `/etc/magvault/allow-loop-devices` was removed.

### 4. Server temp ingest
- `magvault ingest /mnt/mvt-a7m3 --project NewTemp --require-fps 25 --yes`. The fixture is a read-only loop mount of `/wildraid/camtest/images/Sony-ILCE-7M3.img`; masters and @pristine were untouched. Screen: "NEW temp project (requires 25 fps); not encoded…", "proxy none (temp project…)". DB: NewTemp `kind=temp`, 0 encoder_jobs for the mag, clip `proxy_status=none`, project_log INFO "Temp project created with mag … (by magvault@elever)", magcard `project_kind: temp`.
- Real project: there is no Project manager yet, so **RealTest (fps=25) was inserted straight into the live DB**, the same way as the e2e `mkreal`. `ingest /mnt/mvt-ax3 --project RealTest`: "320p job queued", encoder_jobs row queued with 3 encoder_job_clips, clips `pending`.
- **Wrong log line:** the daily log has `2026-12-02T13:56:51Z INFO encoder 320p proxy job queued for 20261127_e5c2fb31-… (1 clips, profile default-320p)` for the **temp** NewTemp mag, but no job exists and the screen says proxy none. The log line doesn't match the DB. Client commits of temp mags (serve) don't log that line.

### 5. Client CLI
- `projects new TestTemp --require-fps 25` OK. `projects edit TestTemp --notes … --require-fps 50` OK.
- Delete asks first. With no TTY: `error: confirmation needed but stdin is not a terminal; re-run with --yes after checking the values`. In a pty: `Delete temp project TestTemp (T)? [y/N]`, where `n` gives `error: cancelled; nothing deleted` and `y` gives `deleted TestTemp (T)`.
- Recreated it. Ingested VG20 fixture with `--no-sync --force` (all fixtures were already in rafiki's dumps.txt). The first attempt without `--force` was refused: "already dumped … pass --force". Then:
  - edit → `error: TestTemp (T) cannot be changed here: locked: 1 mag(s) assigned here; the temp goes to the server with them and the producer edits it there`
  - delete gives the same text with "cannot be deleted here".
- After `sync`: edit/delete → `error: TestTemp (T) cannot be changed here: on the server: the producer renames or merges it in the Project manager`.
- **Stale list:** the first `magvault projects` straight after `sync` still printed `· local temp, 1 mag(s) not on the server yet (locked)`, and temp-projects.txt still held the entry. The next `projects` call showed it as a plain server temp and the file entry was gone. Seen twice (TestTemp, UploadTemp). Lock behaviour was right throughout.
- `projects new testtemp` → `error: the name "testtemp" is already used by TestTemp (T) on this client; pick another name (no merge by name: the producer merges projects on the server)`. `" TESTTEMP "` is refused the same way.
- **Temp with the same name as a real project:** `projects new RealTest --require-fps 25` → `error: the name "RealTest" is already used by RealTest on this client; pick another name (no merge by name: …)` (and `realtest` too). This matches docs/phase2.md "Names" (client refuses any known name), but **not** the plan's expectation "allowed". The server-side case (a temp "Night" beside a real "Night", no auto-merge) passes in the Phase 1 e2e.

### 6. TUI (pty, 150x42, `--scan-root` an empty dir)
- Ingest → `n` opens "New temp project". Name + FPS (◀ 25 fps ▶), Enter → "Project TuiTemp1 (T)", state line "Temp · local · e edit · Del delete". The dropdown lists "RealTest", "NewTemp (T)", "TestTemp (T)", "TuiTemp1 (T) · local (e edit, Del delete)".
- `e` on the local temp opens "Edit temp project" prefilled; editing notes and pressing Enter saved them. Del → "Delete temp project TuiTemp1 (T)? It has no mags; it is not on the server. [ y Delete ] any other key keeps it". `n` → "delete cancelled", `y` deleted it.
- Locked: UploadTemp with a pending mag shows "Temp · local · locked (mags assigned)", and e/Del → "cannot be edited/deleted here: locked: 1 mag(s) assigned here…". Server temp: "Temp · on the server", e/Del → "on the server: the producer renames or merges it in the Project manager". Real: "RealTest cannot be edited here: real project: changed only in the Project manager on the server" (Del is the same).
- A name that's in use (different case) is refused inside the form with the CLI wording. Esc cancels the form (nothing created), Esc → dashboard, `q` exits 0.
- **Intermittent:** 2 of about 20 TUI launches showed a project dropdown containing only "+ new temp project…" (no projects). Not reproduced in 10 later tries. At the time, three older TUI sessions (the 28 Nov binary, PIDs 7806/9958/13342, Wium's) were running on rafiki with the same config. They may be rewriting projects.cache at the same moment.
- tests/tui_pty.py can't send the Delete key: `send \e[3~` is split into Esc + "[3~". A local copy of the driver with a `del` key was used (`~/mvtest-20261202/tui/drv.py`, not in the repo).

### 7. Upload path
- `projects new UploadTemp --require-fps 50 --require-resolution HD --notes "sec7 upload test"`, ingest A7M3 `--no-sync --force`, `sync`. The staging magcard carries `project_kind: temp`, `project_requirements: fps=50 res=HD`, `project_notes`.
- Server: mag 20261127_ea289188… committed, project UploadTemp under the client's UUID 8dd99ac8…, `kind=temp`, requirements and notes from the card, 0 encoder jobs, clips `none`, project_log "Temp project created with mag … (by rafiki@rafiki)". `results/projects.txt` lines are `uuid | name | kind`.
- Unknown project UUID → new temp: this is that same path (the server didn't know 8dd99ac8… or TestTemp's cd131a86…), and both were created as temps.

### 8. Negative / edge
- No client verb can make a real project. `projects new RealX --require-fps 25 --kind real` → `error: unknown option --kind for \`projects\``. `--real yes` → `error: unknown option --real…`.
  - Parser quirk: an unknown flag at the end of the line says `error: --real needs a value` (also `--bogus needs a value`) instead of "unknown option".
- Forged upload: the staging magcard of ForgeReal edited by hand to `project_kind: real` before sync. The server created ForgeReal as **temp**, rewrote the stored magcard to `project_kind: temp`, and queued no 320p job.
- Real edit/delete from the client, by name or UUID, with or without `--yes` or a pty "y": `error: RealTest cannot be changed here: real project: changed only in the Project manager on the server` / `… cannot be deleted here: …`.
- Ctrl+C: SIGINT was sent to the ingest's process group mid-rsync (FX6 fixture into temp CtrlCTemp). Output: `rsync error: received SIGINT, SIGTERM, or SIGHUP (code 20)` / `error: interrupted by operator (SIGINT); nothing committed`, ERROR logged, staging/.incoming left empty, temp not locked.
- Leftover warning (needs a hard kill): kill -9 mid-copy left the folder plus `.files`/`.lock`. The next ingest printed `warning: /home/rafiki/mvclient/staging/.incoming holds 1 folder(s) from an interrupted ingest (not in mags/, not in the database; remove by hand)` with the three paths. The temp stayed unlocked. The leftover (a test artefact) was then removed by hand.
- **Small oddity:** that next ingest was refused for confirmation (no TTY, nothing copied), but the client log still wrote `WARN ingest re-ingest of an already dumped card (…): forced`.

### Other observations
- Section 4's "mixed" wording: warnings like `frame rate 25 fps  mixed (project requires 25 fps)` (double space) warn even when the card's frame rate equals the requirement, for cards marked mixed.
- rafiki's staging list still shows the 7 old courage-era mags as "on the server", although the new server DB doesn't hold them (this was already known before the test).

## State left behind
- Live elever DB now holds the test projects NewTemp (T), RealTest (real, inserted directly), TestTemp (T), UploadTemp (T) and ForgeReal (T). They have 5 mags in total, and 1 queued 320p job for the RealTest mag.
- rafiki: local temp CtrlCTemp (no mags). New test mags are in staging. Fixture images are in `~/mvtest-20261202/images` (unmounted).
- The three running TUIs on rafiki are still the 28 Nov binary until they are restarted.
- elever scratch data: `/wildraid/mvtest-20261202` (repo clone, e2e work dirs, migration copy).
- No USB drives were wiped. zmag, the OS SSD, TESTSET1 and the A039 / 2880-E229 cards weren't touched.
