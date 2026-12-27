# Test plan: Phase 7 steps 2–6 on the test server (names, projects, mag cards, 320p, Project manager)

The hardware test of Phase 7 so far: many-to-many projects and Unassigned (schema 7–9), mag numbers and display names on every screen, `magvault-magcard/2`, `magvault-assignments/2` and the client pull-back, a 320p job for every committed mag (D5), and the Project manager's right pane and `z` (D6). None of it has run on real hardware yet.

It runs **before** step 7 on purpose: step 7 changes the mag folder name and ends with the test mags wiped (PLAN.md D37). The upgrade of existing mags and cards can only be tested on today's test mags.

- **Server:** The test server (<address>). **Client:** the magvault-client VM on test machine A, driven by the runner.
- **Commit under test:** the head of `main` when the run starts (code as at b0a65ae). Record it.
- **Baseline:** `docs/tests/phase5-serval-caa16e6-20261219.md`.
- **Report:** `docs/tests/phase7-names-serval-<commit>-<YYYYMMDD>.md`, with captures in `docs/tests/assets/phase7-names-serval-<commit>-<YYYYMMDD>/` (testing guidelines §10, §11).
- **Rules:** every rule in `docs/testing-guidelines.md` §10 and §11 holds, whether or not a step repeats it. No commits to `main` while the test is open.

## What is tested

| Area | PLAN.md | Steps |
|---|---|---|
| The upgrade: schema 9, every mag linked and numbered, Unassigned | D3, D4 | P03, P04 |
| Old cards become `magvault-magcard/2` | D3 | P05 |
| Display names on every screen and command | D1, D2 | P06 |
| Client: library-mags/3, `MagNew`, the number pulled back | D2, D3 | P07 |
| 320p for every committed mag; merge queues nothing new | D5 | P08, P09 |
| Project manager right pane | D6 | P10 |
| `z` and `magvault zmags project` (admin), none for the producer | D6 | P11, P12 |
| Screen tour of the changed screens | §11 | P13 |

## Out of bounds

Do not touch any of these:
- wildraid and its drives (YGJ84SWA, YGK4DNBA), the old pool `zmag`, the OS disks, orphan mag folders
- sshd configuration, `~magvaultclient/.ssh/authorized_keys`, WireGuard
- `/etc/multipath.conf`; do not flush mpatha
- sdm, sdo, and the failing Seagate Z1Z91EMK (mpathb): never written to
- The alpha server, test machine A's host and every production host. The runner works on the test server and test machine A VM only.

Other limits:
- No `zpool import`, `zpool export`, `zfs destroy`, `zfs rollback` or `zfs receive -F` by hand. A zmag is imported or ejected through the Zmag manager. The only `zfs` command typed is P00's snapshot.
- Do not change a `path.conf` root or `magvault.conf`.
- The sudo password goes into magvault's own popup or hidden prompt only, or comes from `MV_SUDO_PW` in a setup script (§10). Never in a file, a command line, the report or a capture.

zmag-02 (a mirror of ZC20L911 and 314AKTRKFWCC) is the zmag for P11. Check both serials and WWNs before it is imported or written:
- ZC20L911: `0x5000c500a280b904`
- 314AKTRKFWCC: `0x5000039aabb80159`

## Steps

### P00 Backup
Back up the binaries, the config, `/etc/magvault` and the database (`sqlite3 .backup`) into `/home/magvault/backup-<date>-pre<commit>/`. Take the snapshot `wildraid/magvault/db@pre-<commit>`. Keep the database backup: P04 uses copies of it.

### P01 Start state (before the new build)
With the old build still running, record:
- `select value from meta where key='schema_version'`
- each mag: `select id, folder, project_id, status, ingested_at from mags order by ingested_at` (schema 6 still has `mags.project_id`; if it is already gone, record `select mag_id, project_id, mag_number from mag_projects` instead and say so)
- the counts of mags, clips, projects and encoder jobs, and the encoder jobs per mag
- the pools (`zpool list`), zmag-02's drives by serial and WWN (`lsblk -o NAME,SERIAL,WWN,SIZE`)
- `magvault zmags`, `magvault mags`, `magvault projects`, the encoder queue and whether it is paused
- one mag card's text (pick a mag of a real project) and one of a temp mag, if there is one.

### P02 Build and install
1. Build the commit. Install `magvault` and `magvault-helper` on the test server and `magvault` in the client VM. Restart serve.
2. Record the sha256s: both binaries, `/proc/<serve pid>/exe` and the VM's binary.
3. Pause the encoder queue (`magvault encoder pause`) so P08's job counts stay put. Resume it in P09.

### P03 The upgrade on the test server
serve migrated the database when it started. Check:
1. `schema_version` is 9.
2. `PRAGMA foreign_key_check` is empty and `PRAGMA integrity_check` says `ok`.
3. The counts of mags, clips and projects are as in P01. There is one more project: Unassigned, id `00000000-0000-4000-8000-000000000000`, kind `unassigned`.
4. Every mag has exactly one active link, to the project it had in P01: `select mag_id, project_id, mag_number from mag_projects where removed_at is null`.
5. In each project the numbers run 1, 2, 3 … in `ingested_at` order (then folder), with no gaps.
6. `mags` has no `project_id` column any more and has `mixed_cameras`.
7. serve's log has no ERROR since the restart.

### P04 The migration on copies, twice
D3 asks for the migration twice on copies, with the same numbers both times.
1. Make two scratch configs, `/home/magvault/mig-a` and `/home/magvault/mig-b`, each a copy of the server config whose data paths point under that folder, holding a copy of P00's database backup. No path of the live install may appear in them.
2. Run `magvault --config <dir> reconcile --all` once in each (it migrates the database before it reads; it will report every mag folder as missing, which is expected).
3. Compare `select mag_id, project_id, mag_number from mag_projects order by 1, 2` between mig-a, mig-b and the live database: all three must be the same.
4. Delete the two scratch folders.
5. If the owner hands over a copy of the alpha server's database, run steps 1–4 on it too and record the counts. Otherwise SKIPPED (it is still owed for D3).

### P05 Old cards become /2
1. `magvault reconcile --all`. Every online mag whose card was `/1` is rewritten (`format`, `projects`), and its old card is kept as `.magvault/magcard.<stamp>.backup`.
2. Run it again: every mag is `ok`, nothing rewritten.
3. Check the two cards from P01:
   - `format: magvault-magcard/2`
   - no `project_uuid:`, `project_name:`, `project_status:` or `project_kind:` lines
   - a `# projects` section after the header with one line: `<project uuid> | <project name> | <number> | <YYYY_MM_DD_Project_Camera_MagNN>`
   - the number is the mag's number from P03 and the camera part is the profile's `short_name:` (for example `A7SIII`, `FX6`)
   - the manifest and logging sections are unchanged.
4. The ASC MHL of those mags still verifies (magcard.txt is an ignore pattern).

### P06 Names on the server
Display names have the form `YYYY_MM_DD_Project_Camera_MagNN`. Where space is short, the front is cut and the `MagNN` end is kept whole (`2025_05_20…Mag03`). Check each at 150x42 and 120x36, in the TUI as `magvault`:
1. Logging: the mag list and the questions name mags by name.
2. Encoder: the job list and a job's details. The new-job screen lists mags by name, and a new ad-hoc job still works (start one on a small mag, then cancel it).
3. Zmag manager: the mag list, a zmag's contents, the copies column.
4. Library: a project's mags by name.
5. Export bins: an export's clips grouped under their mag's name.
6. Commands: `magvault logging`, `magvault mags`, `magvault zmags mags`, `magvault zmags show zmag-02`, `magvault bins show <export>` name mags by name; `magvault mags show <name>` and `magvault logging show <name>` find a mag by its name, and both print a `folder` line.

serve's answers and log lines still name folders: that is expected (a later step), not a FAIL.

### P07 The client: names and the number pulled back
In the client VM:
1. `magvault mags --project <a real project>` through the gate lists mags by name.
2. Ingest a small test card into that real project (`--no-sync`). The staged card in local staging has `format: magvault-magcard/2` and a `# projects` line with an **empty** number and a name ending in `_MagNew`.
3. `magvault sync`. On the test server the mag is committed. Its server card has the next number in that project and the name ends in `_MagNN`. A 320p job is queued (paused queue). At the end of the same sync (it fetches the assignments after the upload), the staged card gets the same number and name as the server's. The client log has `Mag <folder>: magcard now names it <name> (local staging; previous card backed up)`. The sync output does **not** list the mag as `assigned`. (Corrected after the run at 80f08bb: the plan had this in the second sync.)
4. `magvault sync` again: no card is rewritten.
5. `magvault sync` a third time: still none.
6. `cat <config>/assignments.cache` starts with `format: magvault-assignments/2`, and the new mag's line has its number.

### P08 A temp mag gets its 320p job at commit
1. In the VM, ingest a test card into a **new** temp project (`--project P7-Temp --require-fps <the card's rate>`), then `magvault sync`.
2. On the test server: the temp mag has one 320p job, queued, and its clips' proxy status is `pending` (D5). Before Phase 7 a temp mag had none.
3. `magvault ingest` on the test server into a temp project prints `proxy   320p job queued`. The ingest summary shows the 320p line for the temp project, not "proxy none".

### P09 Merge and approve queue nothing new
1. In the Project manager (as `magvault`), merge P7-Temp into a real project. The confirm popup says the mags move and their cards are rewritten; it does not say jobs are queued. serve's answer is `P7-Temp (T) merged into <project>: 1 mag(s)`, with no `320p job(s) queued` part. The mag still has exactly one 320p job.
2. If P01 showed an old temp mag with clips and no 320p job: approve or merge its temp. The answer says `1 320p job(s) queued` and the mag now has one job. If there is no such mag, SKIPPED.
3. In the VM, `magvault sync`: `assigned  <folder>  now in project <project>  (local staging; card rewritten)`. The staged card names the real project with the mag's number there.
4. Resume the encoder queue (`magvault encoder resume`). The P07 and P08 mags' 320p jobs run and finish; their proxies are under `proxies/`.

### P10 The Project manager's right pane
As `magvault`, in the Project manager, select a real project with several mags:
1. Under its details: `Mags (<n>)`, then one line per mag in number order with its display name in this project, camera, frame rate (`25 fps`, or `25/50 fps` for a mixed card), shoot day and logged count (`<logged>/<clips>`).
2. A cold mag (if the project has one) shows `cold` at the end of its line.
3. Unassigned and an empty project show `Mags (0)` and `(none)`.
4. The help (F1) explains the pane.

### P11 `z`: a project to a zmag (admin)
1. Import zmag-02 through the Zmag manager if it is not mounted (serials and WWNs checked first). Record its free space.
2. In the Project manager, select a real project and press `z`. A popup lists the zmags mounted here, each as `zmag-02   <free> free   <n> of <m> here`. A zmag that is not mounted is not listed.
3. Pick a project whose missing mags do **not** fit (if none, SKIPPED): Enter says the size the missing mags take and the free space, ends with `nothing was queued`, and no copy job appears.
4. Pick a small project whose missing mags fit: Enter asks `Copy <k> mag(s) of <project> to zmag-02 (<size>)?`, with `<c> cold mag(s) skipped.` when the project has cold mags. `y` sends it. One copy job per missing mag appears in the Zmag manager, and each finishes `complete`.
5. `z` on the same project again: `<m> of <m> here` (cold mags aside). Enter says `Nothing to send`.
6. `magvault zmags project <project>` lists the same line for zmag-02. `magvault zmags project <project> zmag-02` refuses with `nothing to send`. On a project with missing mags that fit, it sends the copies and prints serve's answers.
7. With zmag-02 ejected through the Zmag manager, `z` says no zmag is mounted here and points to the Zmag manager.
8. Put zmag-02 back as it was at the start (mounted or ejected), through the Zmag manager.

### P12 The producer has no `z`
As `magvault-producer`, open the Project manager:
1. The keys line has no `z to a zmag`; pressing `z` does nothing.
2. The right pane lists the mags as in P10.
3. `magvault zmags project <project> zmag-02` as the producer is refused by serve (sending copies is the admin's).

### P13 Screen tour
Capture at 150x42 and 120x36 every state of `docs/screen-tour.md` for Logging, Encoder, Zmag manager, Library, Export bins and the Project manager, plus the `z` popup, its refusal and its question. Review every capture (§11): a cut-off name, a missing `MagNN` end, a key shown that does nothing, or wrapping that hides a line is a finding.

### P14 End state
1. Leave the P07–P09 test mags in place (step 7 wipes the test mags later). Leave the encoder queue as it was in P01.
2. Record the end state as in P01, plus the new mags, their links and numbers, and the copy jobs from P11.
3. Write the report (§10): status line, rules kept, the PASS / FAIL / SKIPPED table, evidence per step, the screen review, numbered findings with a suggested fix, the sha256s and the backup location. Search the report and every capture for the password before committing, and say so.

## Known gaps (not FAILs)
- serve's answers and log lines name mags by folder, not by display name.
- `magvault projects show` lists a project's mags by folder, not the right pane's columns.
- New mag folders are still `YYYYMMDD_<uuid>`; the location, camera and kind in the name come with step 7.
