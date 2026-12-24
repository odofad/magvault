# Hardware test: the Phase 5 closing run's fixes on serval, b965c55, 22 December 2026

**Status: PASS with findings.** No blocking FAIL; no step needed the `magvault` sudo password. One step does not pass as written and is non-blocking (no data risk): **F11**. Sync wrote `projects.cache` after its commit, but the cache read straight after the sync did not list the new project P-Fix. One second later the cache was rewritten with P-Fix in it. The likely cause is that the running client TUIs also write the cache; this is not proved (finding 1). 7 findings, below.

- **Plan:** `docs/tests/plans/phase5-close-fixes-serval-20261222.md`.
- **Commit under test:** `b965c55510338f3f60ae92d3738cf0e992e7c16f` (`b965c55`, head of `main`; includes `5f715e4`). **Before:** `827ecb7`.
- **Server:** serval (`ssh serval`). **Client:** claude_vm (`~/mvclient-serval`). Only these two hosts were used.
- **Tester:** a Claude bot on claude_vm, every step run and checked by itself. Times are UTC. The run went from 21 December 23:58 to 22 December 00:19.
- **Captures:** `docs/tests/assets/phase5-fixes-serval-b965c55-20261222/`. `index.md` lists every capture; command output is in its `ev/` folder.
- **Backup:** `/home/magvault/backup-20261222-preb965c55/` on serval. It holds the 827ecb7 `magvault`, the helper, the config folder, `/etc/magvault`, the unit and drop-in, and `magvault.sqlite` (`sqlite3 .backup`, sha256 `76473e1a6e6921a0c409f29b8a7defdcbf60c49d82c4961f0dd529333d01019c`).

## Rules kept

- `/home/ubuntu/MAGVAULT_SERVAL_BRIEF.md`, `docs/testing-guidelines.md` §9–§11 and every "Out of bounds" rule of the plan were kept.
- **No `zpool` command of any kind** was typed, read-only ones included. **No `zfs` command was typed** by hand, so no ZFS snapshot was taken; the `sqlite3 .backup` copy was.
- None of these were touched: wildraid and its drives, the old pool `zmag`, the OS disks, orphan mag folders, the mag folders on zmag-02 from before the wipe, sdm, sdo, mpatha, mpathb, `/etc/multipath.conf`, sshd, `authorized_keys`, WireGuard, elever, dora and the production hosts.
- **No password** was typed, written, put on a command line or put in a file. No sudo popup or prompt came up in this run.
- `/etc/sudoers.d/` was listed at F00 and F13 and is the same: `README llm_runner llm_runner_reset llm_runner_setup magvault-test magvault-zmag serval-test-nopasswd zfs`.
- The 8 card images were attached read-only (`losetup -r`, `mount -o ro`, `ev/mount.txt`), then unmounted and detached at the end.
- The empty folder `/home/magvault/config/""` (from the last run, dated 2026-12-21 21:13:11) is still there, recorded at F00 and F13.
- Nothing of serval's was deleted. The test key `p5-fix-test` was revoked by magvault itself in F02.
- No code was changed. Nothing was committed to `main`, and no pull request was opened.
- The `p5tui` tmux session on serval (an admin `magvault ui`, pid 77875, not this run's) was left alone.

**Slips and deviations, all recorded:**

1. **F02:** a scratch file `/tmp/.f02err` was made on serval to hold stderr and removed in the same command. It was a file the test made, nothing of serval's.
2. **F03.1:** the script `/tmp/magvault-f03-1.sh` was written on serval and left in place, because the plan says nothing is deleted on serval. Its text is `ev/f03-1.sh.txt`.
3. **F09:** two custom jobs were made, not one: one from each session size, so the status line was seen at both sizes. They are f3b7b808 (Mag10, 150x42) and 66980d62 (AX53 Mag02, 120x36), both done.
4. **F11:** a second pull and sync was done to look at the cache again, with no client TUI running. It added mag e0623704 (`2011_05_01_P-Fix_VG20_Mag02`) and its 320p job e4a50ec2.

## Results

| Step | What | Result |
|---|---|---|
| F00 | Backup and start state | PASS |
| F01.1 | Build, install on both hosts, sha256s | PASS |
| F01.2 | `frame rate read again` once per mag | PASS: one line, CX350 `001GW5GN.MXF 12.5i → 25i`; no WARN |
| F01.3 | Second restart: no such line | PASS |
| F01.4 | No `12.5i` in `mags show`, PM, client Library | PASS (finding 6, display only) |
| F02 | `keys generate … \| true` | PASS |
| F03.1 | `settings set bins '""'` refused | PASS |
| F03.2 | Producer `settings set` refused | PASS |
| F04.1 | Zmag manager names | PASS |
| F04.2 | Mag list and `zmags mags` in display-name order | PASS (the Contents pane is not: finding 2) |
| F04.3 | The copy's footer goes from queued to done by itself | PASS |
| F04.4 | Pool health serials; `zmags status` `serial · wwn` | PASS |
| F05 | Library `d`: list without UUID, Player whole folder | PASS (finding 4, display only) |
| F06 | Logging and `magvault logging` order; name widths | PASS |
| F07 | PM `c` on P-Close (T) refused with the notice | PASS |
| F08 | Ctrl+L does nothing; `l` opens the Library | PASS |
| F09 | Status line: UUID 8 + `…`, ends `(not a proxy)` | PASS (findings 3, 5) |
| F10.1 | Client menu `g h: later phases` | PASS |
| F10.2 | Client dashboard follows serve down and up with no key pressed | PASS |
| F11 | Sync refreshes projects.cache after its commit, and the cache lists P-Fix | **FAIL as observed (non-blocking)**: the cache's time is later than the commit, but its content had no P-Fix straight after the sync (finding 1) |
| F12.1 | Producer Settings notice, as `docs/screen-tour.md` says | PASS |
| F12.2 | `docs/formats.md` health file; `status --check` straight away | PASS |
| F13 | End state | PASS |

## Evidence

### F00 Backup and start state (`ev/f00.txt`, 23:59:06)

- **Build and data:** 827ecb7, schema 10; 15 mags, 4 projects, 32 clips, 16 encoder jobs (all done).
- **Keys:** serihopper, magvault-client, rafiki, claude-vm.
- **zmag-02:** ONLINE, 2 copies, auto-backup off.
- **Drop-in:** `RuntimeDirectory=magvault`, `RuntimeDirectoryMode=0755`, `RestartPreventExitStatus=78`.
- **path.conf** sha256 `c72b6eb69e30174586f6da0eb737f672932486b485ea6de014334da3fe4376ae`.
- **dmesg:** no SATA, ata or amdgpu error lines; the buffer has wrapped, and its last line is `[277072.399292]`.
- **Clips by frame rate:** `25/1` 2, `25/1i` 10, `25/2i` 1, `50/1` 19. The one `25/2i` (12.5i) clip is the CX350 Mag01's `CONTENTS/AVCLIP/001GW5GN.MXF`; `logging show` shows it as 12.5i.

### F01 Build and install (`ev/f01-build.txt`, `ev/f01.txt`)

- **Build:** `cargo build --release` as magvault ran 23:59:48–00:05:32, rc 0.
- **sha256 of `magvault`:** `91a27fa8e3d191f11e305614c1da22813abe3d1ba846713d76a3bd03b781d183`. It is the same for the build output, `/usr/local/bin/magvault`, `/proc/<serve pid>/exe` and the client's `~/mvclient-serval/bin/magvault`.
- **`magvault-helper`:** unchanged, `156232619c0e128ebaa7a938aa09e1f4236b0401e42fe765d622925fcb292792`.
- **Version:** `magvault 0.1.0 (b965c55)` on both hosts. The client was installed before it was used.
- **F01.2:** at 00:05:41 the log has one INFO: `frame rate read again in 20261127_Maasai-Mara_CX350_video_e1940463-…: CONTENTS/AVCLIP/001GW5GN.MXF 12.5i → 25i`. There is no WARN.
- **F01.3:** after the restart at 00:05:57 there was no new line; the total stays 1.
- **F01.4:**
  - The database now has `25/1i` 11 and no `25/2i`.
  - `mags show` for the CX350 mag says `rate     25i, 50`.
  - The Project manager's CX350 row reads `25i/50 fps` at both sizes.
  - The client Library lists the mag's 4 clips.

### F02 keys generate to a closed reader (`ev/f02.txt`)

- `magvault keys generate p5-fix-test | true` gave pipestatus `1 0`.
- It said: "discarded, not written; its public key is revoked" and "error: the private key was not handed over: Broken pipe".
- The log has key-add at 00:07:12 and key-revoke at 00:07:13.
- `magvault keys` is as in F00. No private key reached the evidence.

### F03 settings set (`ev/f03.txt`)

- **F03.1:** `/tmp/magvault-f03-1.sh` (`/usr/local/bin/magvault settings set bins '""' </dev/null`) was run as `sudo -n -u magvault -H bash …`.
  - Result: `error: bins: has a quote character: give the path without quotes; nothing was sent`, rc 1.
  - path.conf's sha256 is unchanged, and no new folder appeared.
- **F03.2:** as `magvault-producer`, the result was `error: Settings are the admin's (the account serve runs as); this account cannot change path.conf`, rc 1. path.conf is unchanged, and `/home/magvault/bins` was not created.

### F04 Zmag manager (`ev/f04.txt`)

- **F04.1:**
  - All projects: names such as `ServalTest_A7III_Mag13`, 22 wide, day dropped first.
  - After `f` to ServalTest, every mag reads `2026_11_27 A7III Mag13` whole, at both sizes.
- **F04.2:** the mag list and `magvault zmags mags` are in display-name order.
- **F04.3:** `c` on `2026_11_27 A7III Mag04` (a25b4c7b), with no key pressed after:
  - The footer said `copy of 20261127_Olduvai-Gorge_A7III_video_a25b4c7b… to zmag-02 (primary) queued…` at 00:08:34.
  - By 00:08:41 it said by itself `copy of …a25b4c7b-fce1-411f-8ace-5babb81035cc to zmag-02 done`.
  - Log: queued 00:08:34, started 00:08:36, verified 00:08:39.
- **F04.4:**
  - Pool health has a serial column: sdb `ZC20L911`, sdd `314AKTRKFWCC`.
  - `zmags status zmag-02` has the rows `ZC20L911 · 0x5000c500a280b904` and `314AKTRKFWCC · 0x5000039aabb80159`, and its scan row reads `none yet`.

### F05 Library d

- **List:** at both sizes the list shows the folder without its UUID, cut at its end (`20150101_Ngorongoro-Crat…`).
- **Player pane:** under "mag folder" it shows the whole name, broken after its underscores, UUID included.

### F06 Logging (`ev/f06.txt`)

- The screen and `magvault logging` are in display-name order.
- FX6 Mag08 has 0 clips and is not listed.
- Names drop the day first and are 22 wide; no `…` was seen in these names. The pane shows 10 rows and scrolls.

### F07 Project manager

`c` on P-Close (T) showed at once `P-Close (T) holds 1 mag(s); a temp with mags is merged (m) or approved (a), not closed.` There was no confirm question and nothing was logged. Esc was pressed.

### F08 Server dashboard keys

Ctrl+L leaves the dashboard as it is; `l` opens the Library.

### F09 Status line

- **150x42:** Mag10 (0633749d, Olduvai-Gorge, 1 clip), default-320p, job f3b7b808, queued 00:11:25, done 00:11:36. Status line: `custom job f3b7b808 for 20261127_Olduvai-Gorge_A7III_video_0633749d… queue…e/20261127_Olduvai-Gorge_A7III_video_0633749d…/default-320p/ (not a proxy)`.
- **120x36:** AX53 Mag02 (aafd189e, Ngorongoro-Crater), clip `PRIVATE/AVCHD/BDMV/STREAM/00000.MTS`, job 66980d62, queued 00:11:56, done 00:12:07. Status line: `custom job 66980d62 for 20261127_Ngorongoro-Crater_AX53_vid…oro-Crater_AX53_video_aafd189e…/default-320p/ (not a proxy)`.

### F10 Client dashboard (`ev/f10.txt`)

- **F10.1:** the menu says `g h: later phases`.
- **F10.2:**
  - Serve was stopped at 00:12:50.086.
  - By 00:13:10 both client dashboards showed `◐ server up, committer down` ("The server answers but does not commit (magvault serve is not running).") with no key pressed.
  - Serve was started at 00:13:17, and `● server ready` showed by 00:13:40.

### F11 Sync and projects.cache (`ev/f11.txt`, `ev/f11-watch/`)

**First pass,** with the client TUIs CA (150x42) and CB (120x36) running:

1. A new temp project P-Fix (25 fps) was made, at location Lake-Natron, with the Server target off. The VG20 card was pulled; "Already dumped" was answered with Enter.
2. Mag f927001f was ingested on the client at 00:15:48, server pending. Nothing was committed: the server log only has the client's forwarded WARNs.
3. `projects.cache` had no P-Fix before the sync (count 0).
4. `magvault sync` committed the mag at 00:16:11 (server log) and 00:16:12 (client log). The client log also says `magcard now names it 2011_05_01_P-Fix_VG20_Mag01` at 00:16:13.
5. `projects.cache`'s mtime is 00:16:13.171 UTC, later than the commit, as the plan asks. But **`grep P-Fix projects.cache` straight after the sync found nothing.**
6. At 00:16:14.15 the cache was written again, now with `c80427a2-… | P-Fix | temp`.

The output of steps 5 and 6 was seen in the session but not saved to `ev/f11.txt`; only the "before" count is there.

**Second pass,** with both client TUIs quit and a watcher on the file:

1. Mag e0623704 was pulled into P-Fix at 00:17:20, then synced and committed at 00:17:53. Sync ended at 00:17:53.507.
2. The watcher saw one write, at 00:17:53.087, and it lists P-Fix.
3. This shows that sync writes the cache after its commit. It does not show that a new project appears, because P-Fix was already on the server.

The plan's check (the cache lists P-Fix as soon as sync is done) failed once, with TUIs running. Finding 1 gives the suspected cause.

### F12 Docs

- **F12.1:** as `magvault-producer`, `s` on the dashboard gives a notice at both sizes: "Settings are the admin's: path.conf is changed by the account serve runs as. / Ask the admin (magvault) to change path.conf." This matches `docs/screen-tour.md` line 19. Esc was pressed.
- **F12.2:** `docs/formats.md` line 206 says systemd removes `/run/magvault` when serve stops, "so the file is gone at once and readers say `serve not running` from the first second". At F10.2's stop (00:12:50), `magvault status --check` said `problem: serve not running`, rc 1, and `/run/magvault` was gone.

### F13 End state (`ev/f13.txt`, 00:18:39)

- **Build and data:**
  - `magvault 0.1.0 (b965c55)`, schema 10, `status --check` ok, `pragma integrity_check` ok.
  - 17 mags (+2: the P-Fix Mag01 and Mag02), 5 projects (+P-Fix), 36 clips, 20 encoder jobs (+4, all done).
  - Clips by frame rate: `25/1` 2, `25/1i` 13, `50/1` 21; no `25/2i` left.
- **Keys:** as in F00. `p5-fix-test` was revoked in F02 and is not listed.
- **zmag-02:** primary, mounted, ONLINE, 1.6 GB of 1.9 TB, **3 copies** (F00: 2, plus the F04 copy). auto-backup off; copy_jobs 3 done; last copy Mag04 → zmag-02 done.
- **Still there, as the plan says:** P-Fix, its mags, the F04 copy and the F09 jobs. The encoder queue is running with nothing left to do.
- **Config and system:**
  - sudoers.d is the same as F00.
  - The drop-in has `RestartPreventExitStatus=78`. serve is active, MainPID 1268320, NRestarts 0.
  - path.conf sha256 `c72b6eb6…` is as in F00, and the `""` folder is still there.
- **sha256s:**
  - `/usr/local/bin/magvault` and `/proc/1268320/exe`: `91a27fa8e3d191f11e305614c1da22813abe3d1ba846713d76a3bd03b781d183`.
  - Helper: `156232619c0e128ebaa7a938aa09e1f4236b0401e42fe765d622925fcb292792`.
- **Health file:** `format: app-health/1`, `state: ok`.
- **dmesg:** 82 new lines after `[277072.399292]`: 76 `audit` and 6 `kauditd_printk_skb`. There are no SATA, ata, ahci, amdgpu, error, reset or timeout lines.

## Screen review (§11)

24 screen states were captured, most at both sizes; `index.md` has the list. Display-only points:

- **Zmag manager:** the Contents pane is out of order (finding 2). At 120x36 the copy footer belongs to the session that made the copy (the copy was made at 150x42).
- **Encoder:** the new-job mag list is out of order (finding 3). At 120x36 the status line's middle cut hides `queued` and the profile's start (finding 5).
- **Library `d`:** at 120x36 the Player's UUID line touches the pane border (finding 4).
- **Project manager at 120x36:** names are cut to `ServalTest…Mag01` and `P-Close_VG…Mag01` (finding 7).
- **Colour:** the `.ans` captures show no colour problems: the copy footer, the pool health and the status line.

## Findings

1. **F11: a stale projects.cache after `magvault sync` while client TUIs run.**
   - **What:** after sync's commit the cache's mtime was later than the commit, yet it did not list the new project P-Fix. One second later it did.
   - **Suspected cause (not proved):** two writers of `projects.cache`. `client::sync::run()` calls `client::projects()` after its commits. The client TUIs also call `client::projects()` on their 30 s refresh, with an `atomic_write` of whatever their answer held. A TUI answer fetched before the commit and written after sync's write puts the old list back.
   - **Fix:** write the cache only if the answer is newer than what the file holds: a fetched-at time or the server's event sequence in the cache header, with the writer checking it (or comparing under a lock) before replacing the file. Also add a test with two writers.
2. **Zmag manager Contents pane is not in display-name order.**
   - **What:** zmag-02's contents list `ServalTest_A7III_Mag13` before `P-Close_VG20_Mag01`. The P-Close mag's day is 2011_05_01, so it comes first by D2 (`cap-f04-zmag-servaltest-*`).
   - **Fix:** sort the copies by the display-name key the mag list uses.
3. **Encoder new-job mag list is not in display-name order.**
   - **What:** the list runs FX6 Mag03, FS7 Mag09, A7III Mag13, A7III Mag04, … then 2015 and 2011 mags (`cap-f09-newjob-mags-150x42.txt`).
   - **Fix:** sort it like every other mag list (day, project, camera, number).
4. **Library `d`, 120x36: the Player pane's UUID line touches the border.**
   - **What:** the last line of the broken "mag folder" name starts in the pane's first column, with no margin (`cap-f05-library-d-120x36.txt`).
   - **Fix:** wrap inside the pane's inner width, with the same left margin as the other lines.
5. **Encoder status line at 120x36: the middle cut hides the key words.**
   - **What:** `…AX53_vid…oro-Crater_AX53_video_aafd189e…/default-320p/ (not a proxy)` drops `queued` and repeats the folder name.
   - **Fix:** shorten the folder (8-character UUID) in both places before cutting, and cut the path rather than the verb.
6. **`mags show` rate line: `25i, 50` has no unit.**
   - **What:** the Project manager says `25i/50 fps`.
   - **Fix:** print `rate     25i, 50 fps` (or `25i / 50 fps`, as the PM does).
7. **Project manager at 120x36 cuts mag names in the middle** (`ServalTest…Mag01`, `P-Close_VG…Mag01`).
   - **What:** this is consistent with D2's cut, so it is probably as designed.
   - **Fix:** none unless D2 wants the camera kept. Recorded only.

## Secret search

Before committing, the report, every capture, every `ev/` file and the scripts were searched for `PRIVATE KEY`, `BEGIN OPENSSH`, `AAAAC3NzaC1lZDI1NTE5` and `password`/`passwd` followed by `:` or `=` and a value. **Nothing was found.** A `grep -F -f` against the real passwords was not possible, because none is held by the tester and none was used in this run. The public-key fingerprints in `ev/f00.txt` and `ev/f13.txt` are `SHA256:` fingerprints, not keys.
