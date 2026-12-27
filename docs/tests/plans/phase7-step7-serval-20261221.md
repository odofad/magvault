# Test plan: Phase 7 step 7 (the ingest facts), on the test server

The hardware test of Phase 7 step 7 (PLAN.md D37, D39, D40): schema 10 on the test server's real data, the locations and people lists, then the test server's test mags cleared and the eight card images ingested again under the new folder names.

- **Server:** The test server (`ssh <test-server>`). **Client:** The test client. Read `the test server's brief` on the test client first (testing guidelines §9, "Where hardware tests run").
- **Tester:** a Claude bot on the test client that runs and checks every step itself. No LLM runner.
- **Commit under test:** the head of `main` when the run starts. Record it. **Before:** what the test server runs now (the last run left `ec03615`).
- **Report:** `docs/tests/phase7-step7-serval-<commit>-<YYYYMMDD>.md`, captures in `docs/tests/assets/<same name>/` (§10, §11).
- **Rules:** every rule in `docs/testing-guidelines.md` §9, §10 and §11, whether or not a step repeats it. No commits to `main` while the test is open: the report goes on its own branch.

## The rerun (after 870d8db)

The first run at `870d8db` stopped at S04.1: producers could not read the lists serve wrote (finding 1, fixed in `97d5108`); the schema upgrade was not logged (finding 2, fixed in `d8fe3e7`). The test server is at schema 10 already and its 11 cards have the four keys. Rerun from S00 on the head of `main`, with these changes:

- **S02:** schema 10 is already there, so there is no upgrade line to see; check the rest of S02. After the restart, `config/locations.txt` and `people.txt` (left by the first run) have the config folder's group (`magvault-producer`) and mode `0640` (`ls -l`).
- **Before S04:** stop serve, delete those two files (they hold the first run's adds), start serve. S04 then starts from empty lists as written.
- **S03:** every mag `ok` on the first pass (the first run rewrote them).
- The upgrade's log line is checked in S07 instead: after the fresh `magvault init` nothing is logged (a new database starts at 10).
- No `zpool` command, read-only ones included (the first run ran `zpool list`).

## What is tested

| What | PLAN | Steps |
|---|---|---|
| Schema 10 on real data: each mag's primary project; reconcile adds the four card keys once | D37, D39 | S02, S03 |
| Locations and people lists: CLI, server TUI, client sync and cache, refusals | D37, D39 | S04, S05, S06 |
| Test mags cleared, fresh install | D37 (owner, 21 December 2026) | S07 |
| Ingest: location, operator, camera short name, kind, the full folder name before confirming | D37, D39, D40 | S08, S09, S10 |
| An offline client with an old or no list | D37 (the SOP) | S11 |
| Folder names read from the front and the end (gate, serve, staging, Zmag manager) | D37 | S09, S12 |

## Out of bounds

- wildraid and its drives, the old pool `zmag`, the OS disks, orphan mag folders
- sshd configuration, `~magvaultclient/.ssh/authorized_keys`, WireGuard
- `/etc/multipath.conf`; do not flush mpatha
- sdm, sdo, the failing Seagate Z1Z91EMK (mpathb)
- The alpha server, test machine A and the production hosts. Work on the test client and the test server only.
- `/etc/sudoers.d/`: record what is there (S01), change nothing.
- No `zpool` commands, `zfs destroy`, `zfs rollback` or `zfs receive -F`. zmag-02 is left as it is and not used in this run: after S07 the fresh database does not know it.
- The card images in `/home/ubuntu` are opened read-only (`losetup -r`, `mount -o ro`) and never written. The originals on the alpha server are not touched.

## Sudo

No step needs the `magvault` account's sudo password. A step that would need it (a magvault popup asking for the password) is **sudo: Wednesday**: do not answer the popup, press Esc, and list the step in the report as deferred. Setup commands use the test server's passwordless `sudo` as the brief says.

## Steps

### S00 Backup
Back up the binaries, the config folder and `/etc/magvault` into `/home/magvault/backup-<date>-pre<commit>/`. The owner decided on 21 December 2026 that the test server's test mags, proxies, exports and database need no backup: S07 clears them.

### S01 Start state
Record: the installed build (`magvault --version`), `schema_version` (9), the number of mags and projects, `magvault mags` (names), two mag cards' header and `# projects` lines, the encoder queue and whether it is paused, and `ls -l /etc/sudoers.d/` (record only).

### S02 Build, install, schema 10
1. Build the commit; install `magvault` and `magvault-helper` on the test server and `magvault` on the test client. Restart serve. Record the sha256s (both binaries, `/proc/<serve pid>/exe`, the client's).
2. `schema_version` is 10. `PRAGMA foreign_key_check` prints nothing.
3. Every mag has `primary_project_id` set, and it is the mag's first live project: `select count(*) from mags m where primary_project_id is not (select l.project_id from mag_projects l where l.mag_id = m.id and l.removed_at is null order by l.added_at, l.rowid limit 1)` is 0. `location`, `kind` and `camera_operator` are empty for every mag.
4. serve starts and writes `.results/locations.txt` and `.results/people.txt` (each the version line and the column line only).

### S03 Reconcile adds the card keys once
1. `magvault reconcile --all`: each mag card is rewritten once, with its backup, and now has `location:`, `kind:`, `camera_operator:` (empty) and `primary_project:` (its first project's UUID) after `gamut:`.
2. Run it again: every mag `ok`, nothing rewritten.

### S04 The lists on the command line
As `magvault-producer` on the test server (wait for serve's answer each time):
1. `magvault locations add Maasai Mara` answers `location Maasai-Mara added`. Add `Ngorongoro-Crater`, `Serengeti` and `Test-Retire`.
2. Refusals, each with nothing sent: `locations add maasai-mara` (on the list), `locations add Mara/North` (letters, digits and -), a 25-character name (longer than 24).
3. `magvault locations retire Test-Retire --yes` answers `… retired; mags that have it keep it`. `locations add Test-Retire` is refused: a retired name is not taken again. `magvault locations` lists it last, as retired, and ends `3 in use, 1 retired`.
4. `magvault people add Anna Kirui` and `people add John Smith`. `people add john smith` is refused (on the list). `people add Anna_K` is refused (the `_`). Note John Smith's id from `magvault people`.
5. `magvault people correct "John Smith" "John Smyth"`: `person John Smith is now John Smyth`; `magvault people` shows the same id.
6. serve's log has one INFO `lists` line per change, `location-add by magvault-producer: …` and so on, and a WARN line per refusal serve made.
7. As `magvault` (the admin) the same commands work; the log names `magvault`.

### S05 The lists in the server TUI
At 150x42 and 120x36:
1. As `magvault-producer`, Project manager, `l`: the popup lists the locations (Test-Retire dimmed, `retired`) and, after Tab, the people. The keys line names `l lists`.
2. `a`, type `Olduvai Gorge`, Enter: serve's answer says `location Olduvai-Gorge added`; `l` again shows it.
3. `r` on Olduvai-Gorge asks "Retire Olduvai-Gorge?"; `n` sends nothing.
4. Tab, `c` on Anna Kirui, change it to `Anna W Kirui`, Enter: accepted; the id is the same in `magvault people`.
5. As `magvault`: Settings, Ctrl+L opens the same popup. The Settings and Project manager help (F1) name the keys.

### S06 The client's copy
On the test client:
1. Before syncing, `magvault locations` says `no locations yet: connect to the server and run magvault sync` (if the client has never synced a list) or shows its old copy with its time.
2. `magvault sync`: its log has `locations synced: 4 in use` and `people synced: 2`. `magvault locations` lists the four names in use (not Test-Retire) and ends `4 location(s), synced <today>`; `magvault people` lists two names.
3. `<config>/locations.cache` and `people.cache` start with their version lines.
4. `magvault locations add X` is refused: lists change on the server.

### S07 Clear the test server's test data (owner, 21 December 2026)
1. Stop serve. Delete the contents of the `mags`, `proxies` and `bins` roots and the database file (paths from `path.conf`); leave the roots themselves, the config folder, the profiles, `locations.txt`, `people.txt` and `client-keys.txt`.
2. `magvault init` creates a fresh database (schema 10). Start serve. Re-create the project `TestProject` (requires 25 fps) in the Project manager.
3. On the test client clear the client's staging of the old mags (`magvault staging`; they are no longer on the server). The client remembers the images as dumped, so S08 passes `--force`.
4. Record what was deleted (counts and sizes) and that nothing else changed.

### S08 Ingest on the command line, every image
For each image (`Panasonic-AG-CX350`, `Sony-FDR-AX3`, `Sony-FX6-ACAE-E116`, `Sony-FX6-PMHOME`, `Sony-ILCE-7M3`, `Sony-NEX-VG20`, `Sony-PXW-FS5`, `Sony-PXW-FS7`): attach and mount it read-only on the test client and ingest it into TestProject from the client, with `--location Maasai-Mara` (or another location in use) and `--operator "Anna W Kirui"` for half of them and no `--operator` for the others, `--force --yes`, and `--camera <profile>` only where the guess fails (record it). Then `magvault sync`.

For each:
1. The summary, before anything is copied, has `location`, `operator` (the name, or `not set (say who in Notes; a logger sets it)`), `kind` and `folder <name>/  (fixed for good)` lines.
2. The folder name is `<shoot day>_<location>_<short name>_<kind>_<uuid>`: the profile's short name (`CX350`, `AX53`, `FX6`, `A7III`, `VG20`, `FS5`, `FS7`), `Mixed` for a card of several cameras. The kind is `video` for each of these cards (their JPGs are thumbnails in `THMBNL`/`Thmbnl`, not photos in `DCIM`).
3. The test server commits it under the same name. Its card has `location:`, `kind:`, `camera_operator:` (the person's id, or empty) and `primary_project:` (TestProject's UUID), the same as the staged card. The database has the same values.
4. `Sony-FX6-PMHOME` holds licence files only (no clips): without `--allow-empty` ingest refuses under `--yes`; with it, the mag's kind is `video`.
5. `Sony-FDR-AX3`: the camera is guessed from the clip sidecar's model, which the camera writes as `FDR-AX53` (the image's name is the owner's label). Record what is detected; it is not a FAIL.
6. Record each image's name, folder name, clips and the time the ingest took.

### S09 Ingest without --yes, and the refusals
1. Ingest one image without `--location` and without `--yes` (on a terminal): ingest asks for the location from the list (Test-Retire is not offered), then the operator, with "not on the list (say who in Notes)" last. Answer, then decline the final question: nothing is written.
2. Under `--yes` without `--location`: `--yes needs --location <name> (see magvault locations)`. With `--location Test-Retire`: not on the locations list. With `--location Nowhere`: the same. With `--operator Nobody`: not on the people list.
3. On the test server, a server ingest of the FS7 image (copied to `/tmp`, attached read-only there) with `--location Serengeti --yes`: the folder is `…_Serengeti_FS7_video_…`. Unmount, detach and delete the copy.

### S10 Ingest in the client TUI
At 150x42 and 120x36, on the test client, `magvault ui`, Ingest, one image:
1. 4 Details has Location `(pick one)` and Operator `(not set: say who in Notes)` rows; the tick line shows `✗ location`; `p` says Pull needs a location.
2. Enter on Location: a picker of the four names in use. Enter on Operator: the two people, then "not on the list". Pick both.
3. The pull bar shows `folder <date>_<location>_<camera>_video_…`. `p` pulls; the mag on the test server has that name and the chosen operator's id.
4. The Ingest help (F1) names Location and Operator and `docs/sop/field-shoot.md`.

### S11 An offline client
1. On the test client, with the server unreachable (stop the client's link the way the brief says, or `--no-sync`): ingest with `--location Maasai-Mara --no-sync` works from the cached list; the mag stays pending and syncs later under the same name.
2. Move `locations.cache` aside: ingest says the list was never synced and to connect and run `magvault sync`, and copies nothing. Put it back.
3. On the test server add `Lake-Natron`. The offline client refuses `--location Lake-Natron`, saying when its list was synced. After `magvault sync` it is accepted.

### S12 The new names elsewhere
1. `magvault mags`, the Library, the Project manager's right pane and the Encoder show the display names (`YYYY_MM_DD_TestProject_<camera>_MagNN`); `d` shows the new folder names.
2. `magvault reconcile --all`: every mag `ok`.
3. `magvault encoder clips <folder name>` and `<display name>` both work. A cold pull or zmag copy is not part of this run.
4. The client TUI's plain wording (details off) shows a mag as `mag <date> <location> <camera>`.

### S13 Screen tour
Capture at 150x42 and 120x36: the lists popup (both tabs, typing, the retire question), the client Ingest screen with Location and Operator picked and the pull bar's folder, the Project manager with the new mags, and the Library. Review every capture (§11).

### S14 End state
1. Leave the new mags, the lists and TestProject in place for the next phase. Leave the encoder queue running or paused as in S01.
2. Record the end state as in S01, plus the lists and the new folder names.
3. Write the report (§10): status line, rules kept, the PASS / FAIL / SKIPPED / deferred table, evidence per step, the screen review, numbered findings with a suggested fix, the sha256s, the backup location. Search the report and every capture for secrets before committing, and say so.

## Known gaps (not FAILs)
- The mag card stores the camera operator's id, not the name. The screens show the name from the people list.
- People have no retire or delete yet.
- Logging (Phase 8) does not use the lists yet; Logging setup (D10) comes then.
- `docs/sop/field-shoot.md` is a draft for the owner's review.
