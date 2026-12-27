# Test plan: the fixes of the step 7 rerun, on the test server

A short retest of the 19 findings of `docs/tests/phase7-step7-serval-9cf7dc3-20261221.md`, fixed in `da28e35`…`d6d26e7`. No wipe; one image is pulled again. About an hour.

- **Server:** The test server (`ssh <test-server>`). **Client:** The test client. Read `the test server's brief` on the test client first.
- **Tester:** a Claude bot on the test client that runs and checks every step itself. No LLM runner.
- **Commit under test:** the head of `main` (record it; it must include `d6d26e7`). **Before:** `9cf7dc3`.
- **Report:** `docs/tests/phase7-step7-fixes-serval-<commit>-<YYYYMMDD>.md`, captures in `docs/tests/assets/<same name>/` (testing guidelines §10, §11). Commit it to its own branch, `claude/phase7-step7-fixes-serval-<commit>-<YYYYMMDD>`, not to `main`.
- **Rules:** every rule in `docs/testing-guidelines.md` §9–§11. No commits to `main` while the test is open.

## Out of bounds

- wildraid and its drives, the old pool `zmag`, the OS disks, orphan mag folders
- sshd configuration, `~magvaultclient/.ssh/authorized_keys`, WireGuard
- `/etc/multipath.conf`; do not flush mpatha; sdm, sdo, the failing Seagate Z1Z91EMK (mpathb)
- The alpha server, test machine A and the production hosts. Work on the test client and the test server only.
- `/etc/sudoers.d/`: record what is there, change nothing.
- No `zpool` command of any kind, read-only ones included. No `zfs destroy`, `zfs rollback`, `zfs receive -F`. zmag-02 is not used.
- The card images in `/home/ubuntu` are opened read-only (`losetup -r`, `mount -o ro`).
- Nothing is deleted on the test server. The duplicate test mags stay (owner, 21 December 2026).

## Sudo

No step needs the `magvault` account's sudo password. If a magvault popup asks for it, press Esc and mark the step **sudo: Wednesday**.

## Steps

### F00 Backup and start state
Back up the binaries, the config folder and `/etc/magvault` into `/home/magvault/backup-<date>-pre<commit>/`, and copy the database file there too. Record the build, `schema_version`, the mags and projects, the locations and people lists, the encoder queue, and `ls -l /etc/sudoers.d/`.

### F01 Build and install
Build the commit; install `magvault` and `magvault-helper` on the test server and `magvault` on the test client; restart serve. Record the sha256s (both binaries, `/proc/<serve pid>/exe`, the client's).

### F02 serve without a database (finding 11)
1. Stop serve. Rename the database file to `<name>.aside` (setup).
2. Start serve: it exits; its output and the daily log say `no database at <path>: run magvault init (check path.conf if it should be there)` (ERROR `system`). No new database file is made.
3. `magvault reconcile --all` refuses with the same words.
4. Rename the file back; start serve; `magvault mags` lists the mags as in F00.

### F03 Two client TUIs on one config (finding 1)
1. On the test client start two `magvault ui` at once on the same config: CA at 150x42, CB at 120x36. Open Ingest in both, pick a card, and press Enter on Location in both, five times each.
2. Both show the picker every time; neither says "cannot replace locations.cache". Capture one of each.
3. Afterwards the config folder holds no `.locations.cache.*.tmp` or `.people.cache.*.tmp`.
4. Make the server unreachable for CB the way the brief says (or stop serve for a moment): Enter on Location still offers the cached names. Bring it back.

### F04 Client screens (findings 3, 12, 13, 15)
1. The first frame of `magvault ui` says `○ connecting…`, not "no server configured" (capture right after start).
2. Ingest at 120x36: the keys line names `y sync` and `l log` and fits; an unset Operator reads `(not set)`; F1 says to leave it unset and say who in Notes.
3. The dashboard's Recent activity: long lines wrap under their start, nothing cut at the edge. No line reads "Mag mag"; mags read `Mag <day> <location> <camera>`.

### F05 A typed card path and the Targets line (findings 2, 14)
1. In CB, type the path of an image already ingested (the A7 III). The Card pane shows its dump status (`● 2 copies · on server`), not "not checked (typed path)".
2. Pick TestProject, a location and an operator; `p` asks "Already dumped … Pull again as a new mag". Enter pulls it (a new duplicate mag, kept).
3. Within a few seconds of the pull's end, CB's Targets line counts one more on the server. CA, open on Ingest, shows the new count within a few seconds as well, without a key.

### F06 A scanned card is not a drive (finding 16)
Start the client TUI with `MAGVAULT_SCAN_ROOTS` on the image folder: the FX6 PMHOME image is a card in 1 Detected and not a drive in Targets.

### F07 Server lists popup (findings 8, 9, 17)
As `magvault-producer`:
1. Project manager, `l`, `r` on a location in use: the question shows in the popup; `n` keeps the popup open with "<name> not retired; nothing sent".
2. With the popup open in session A, correct a person's name in session B (`magvault people correct`). In A, Tab twice: the new name shows. Close and reopen with `l`: it shows too.
3. As `magvault`: Settings' keys line names `Ctrl+L lists`.

### F08 Project manager and Library (findings 4, 5)
At 150x42 and 120x36:
1. TestProject in the Project manager: at most 4 log lines, then "… N older line(s): magvault projects show <name>", and the "Mags (N)" list is on screen.
2. Library, TestProject: the mags read `2026_11_27 FX6 Mag03` and the like, day and camera whole. `d` shows the folder names; `d` again goes back.

### F09 Command line (findings 6, 7, 10, 18)
1. `magvault mags --project TestProject`: in display-name order.
2. `magvault encoder`: if more than 10 jobs are finished, it ends "… N older finished job(s): magvault encoder status --all"; `magvault encoder status --all` lists them all.
3. On the test client, `magvault locations` and an offline ingest refusal (as in the last run's S11.3) give the sync time the same way, in local time and the configured date format.
4. On the test server, `magvault init` on the existing config (as in the last run's S07 slip, with `--config`): a kept profile's note names the keys that differ ("… in gammas, short_name; …").

### F10 Staging when the server lacks a mag (finding 19)
1. Setup on the test client: make a staged mag the server does not have. Copy one staged mag folder to a new folder name with a fresh UUID (`<day>_<location>_<camera>_video_<uuid>`), and add that name to staging's synced list as Magvault writes it.
2. `magvault staging` lists it as "marked synced, but the server does not have it now (cleared there?): staging is the only copy besides the card; never removed".
3. `magvault staging clean` keeps it with the same words; `magvault staging clean <folder> --yes` refuses.
4. Remove the copy and its line again (setup).

### F11 Temps let go at sync; sync refreshes the caches (finding 19)
1. In the client TUI create a local temp project `P-LetGo` (`n`) and pull one image into it to local staging only, without the server (no server target).
2. Setup: move that staged mag folder out of staging to `/tmp` on the test client.
3. `magvault sync`: the log has `temp project P-LetGo: mag <folder> is no longer on this client; let go`; the TUI shows the temp free (e edit works).
4. Move the folder back and run `magvault sync`: the mag commits, and the test server lists P-LetGo as a temp project holding it.
5. After a sync, `projects.cache` and `requirements.cache` on the test client have the sync's time.

### F12 The CX350's frame rate (note B; record only)
For one CX350 clip, record what `magvault` shows (`magvault mags show`), what `ffprobe -show_streams` says (`r_frame_rate`, `avg_frame_rate`, `field_order`) and the frame rate in the card's own clip XML. Say whether `12.500i` matches any of them. This is not a FAIL either way.

### F13 Screen tour and end state
1. Capture at 150x42 and 120x36 every screen above; review each (§11).
2. Leave the new mags and P-LetGo in place. Record the end state as in F00.
3. Write the report (§10): status line, rules kept, the PASS / FAIL / SKIPPED table per finding, evidence, the screen review, numbered findings with a suggested fix, sha256s, the backup location. Search the report and captures for secrets before committing, and say so.
