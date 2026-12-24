# Phase 7 step 7 fixes at `d183c52` on **serval**, 2026-12-21

- **Status:** **PASS with findings.** No blocking FAIL.
  - 16 of the 19 findings of the step 7 rerun are fixed as the plan says.
  - Three are only partly fixed or not fixed. All three affect display only:
    - Finding 4: at 120x36 the Project manager's mag list is still off the pane.
    - Finding 5: at 120x36 the Library cuts the camera.
    - Finding 16: the FX6 PMHOME image is still offered as a drive. The cause is that my finding 16 described the problem wrongly (see F06).
- **Machines:** server serval; client claude_vm. No other host was used.
- **Date:** 2026-12-21, 18:52–19:14 UTC (20:52–21:14 SAST). All times below are UTC.
- **Tester:** Claude on claude_vm. Every step was run and checked directly.
- **Commit:** `d183c525423e70ca49eb8aadb70a0289c1e030dc` (head of `main`; it includes `d6d26e7`). Before: `9cf7dc3`.
- **Plan:** `docs/tests/plans/phase7-step7-fixes-serval-20261221.md`.
- **Evidence:** `docs/tests/assets/phase7-step7-fixes-serval-d183c52-20261221/`. The screen captures are `cap-*.txt`, and the command output is in `evidence/`.
- **Backup:** `/home/magvault/backup-20261221-pred183c52/` on serval, and the snapshot `wildraid/magvault/db@pre-d183c52`.

## Rules kept, and the slips

- Not touched: wildraid's drives (apart from F00's snapshot and normal magvault data), the old pool zmag, the OS disks, orphan mag folders, sshd, `~magvaultclient/.ssh/authorized_keys`, WireGuard, `/etc/multipath.conf`, mpatha, sdm, sdo, Z1Z91EMK, elever, dora and the production hosts.
- **No `zpool` command of any kind was run.** No `zfs destroy`, `rollback` or `receive -F`. zmag-02 was not used. The only zfs commands were F00's snapshot and its read-only listing.
- `/etc/sudoers.d/` was recorded in F00 and at the end: the same 8 files with the same times. It was not changed.
- **Nothing was deleted on serval.** F02's rename was undone, and the database file is back.
- No code, `path.conf` or `magvault.conf` was changed.
- **Card images:** the eight images were opened read-only only (`losetup -r`, `mount -o ro`) and detached at the end.
- **Setup undone on claude_vm:** F10's copy and its synced-list line were removed, and the synced list is byte-identical to before. F11's mag was moved back.
- No password was typed. No sudo popup appeared.
- No slips.
- **Changes beyond the plan, each undone or recorded:**
  - **Snapshot:** F00 also took the `db@pre-d183c52` snapshot (§10).
  - **F07.2:** I corrected "John Smyth" to "John Smith" and then back again, so the people list ends as it started (two INFO lines in serve's log).
  - **F03.4, CB cut off:** the brief names no way to cut one client off without touching networking. Stopping serve only gives "◐ server up, committer down", and the client can still read the server's lists. So CB alone was restarted with a stand-in `ssh` early in its `PATH`, which fails like an unreachable host (exit 255). No network setting was changed. CB was then restarted normally.
  - **F11.2:** the staged mag was moved to a folder in my scratchpad on claude_vm instead of bare `/tmp` (same effect).
  - **Scan roots:** F03, F06, F11 and some F13 captures used `MAGVAULT_SCAN_ROOTS` pointing at the image mounts, so the cards are detected.
- **New mags, kept as the plan says:**
  - `2026_11_27_ServalTest_A7III_Mag13` (F05);
  - `2011_05_01_P-LetGo_VG20_Mag01` in temp project P-LetGo (F11).

## Result per finding of the step 7 rerun

| # | Finding | Step | Result |
|---|---|---|---|
| 1 | Two client TUIs race on the list caches | F03 | **PASS** |
| 2 | A typed path skips the dump check | F05.1–2 | **PASS** (note A) |
| 3 | "Mag mag" | F04.3 | **PASS** |
| 4 | Project manager: the mag list cannot be seen | F08.1 | **PASS at 150x42, FAIL (non-blocking) at 120x36** (new finding 1; the "older" count is wrong, new finding 2) |
| 5 | Library cuts the names; `d` does nothing | F08.2 | **PASS at 150x42, FAIL (non-blocking) at 120x36** (new finding 3) |
| 6 | `encoder` hides older jobs | F09.2 | **PASS** |
| 7 | `mags` order | F09.1 | **PASS** |
| 8 | `n` on retire closes the popup | F07.1 | **PASS** |
| 9 | Ctrl+L not on the Settings keys line | F07.3 | **PASS** |
| 10 | Two time formats for one sync | F09.3 | **PASS** |
| 11 | serve creates a database | F02 | **PASS** (new finding 7) |
| 12 | Operator row cut at 120x36 | F04.2 | **PASS** |
| 13 | Ingest keys `y`, `l` not shown | F04.2 | **PASS** |
| 14 | Targets count stale after a pull | F05.3 | **PASS** |
| 15 | "no server configured" first frame | F04.1 | **PASS** |
| 16 | PMHOME offered as a drive | F06 | **FAIL (non-blocking)** (new finding 4) |
| 17 | Lists popup does not refresh | F07.2 | **PASS** |
| 18 | `init` names what differs | F09.4 | **PASS** (note C) |
| 19 | Client leftovers after a wipe | F10, F11 | **PASS** (new finding 5) |
| B | CX350 `12.500i` | F12 | **Recorded** (new finding 6) |

## Evidence

### F00 Backup and start state (18:52)
- `/home/magvault/backup-20261221-pred183c52/` holds:
  - `magvault` (`cb273cc0…`, at `9cf7dc3`) and `magvault-helper` (`f3958def…`);
  - `config/`, `etc-magvault/`, and the serve unit with its override;
  - `magvault.sqlite` made with sqlite3 `.backup`: integrity `ok`, schema 10, sha256 `b03510cd083cf8e897136d6319293c8455ff05a790b5ed48cf62cd63adf1367c`.
- Snapshot `wildraid/magvault/db@pre-d183c52`.
- **Start state:**
  - `magvault 0.1.0 (9cf7dc3)`, schema 10: 12 mags, 2 projects, 27 clips, 11 jobs, all done. The queue was running.
  - Locations: Lake-Natron, Maasai-Mara, Ngorongoro-Crater, Olduvai-Gorge and Serengeti in use, and Test-Retire retired.
  - People: Anna W Kirui `418b1468…` and John Smyth `ff0ee722…`.
  - `/etc/sudoers.d/`: `README`, `llm_runner`, `llm_runner_reset`, `llm_runner_setup`, `magvault-test` (2026-12-20 19:19:42), `magvault-zmag`, `serval-test-nopasswd`, `zfs`.
- Output: `evidence/f00.txt`.

### F01 Build and install (18:52–18:59)
- Built on serval as `magvault` from 18:52:54 to 18:58:31 (5 min 37 s), rc 0, no warnings. Installed at 18:59:39, and serve restarted (pid 1165192).
- `magvault` sha256 `2f2569e51fe5d269ce114e6153c013b056bceceb4d5dabdd6e97a1096a51bd7f`: the same in the build, `/usr/local/bin`, `/proc/1165192/exe` and the client.
- `magvault-helper` sha256 `f3958def4a25bfe878690313a7d608e5674d25c17885468cfaa2b45d1f4808e3` (unchanged).
- `magvault 0.1.0 (d183c52)` on both hosts; `status --check` gave `ok`. Schema 10, `foreign_key_check` empty.
- Output: `evidence/f01.txt`.

### F02 serve without a database (19:00)
- With serve stopped, I renamed `magvault.sqlite` to `magvault.sqlite.aside`.
- **Starting serve:**
  - It exited with status 1. The journal and the daily log both say `no database at /srv/magvault/db/magvault.sqlite: run `magvault init` (check path.conf if it should be there)`, logged as `ERROR system`.
  - No new database file was made; the folder held only the `.aside` file.
  - systemd's `Restart=` started serve again every 5 s, so the log has three such ERROR lines (new finding 7).
- **Commands while the file was aside:**
  - `magvault reconcile --all` refused with the same words, rc 1.
  - `magvault mags` as the producer said "database … does not exist (run `magvault init` and start serve first)", rc 1.
- **Restored:** I stopped serve, renamed the file back and ran `systemctl reset-failed`. serve then started (19:00:21), and `magvault mags` lists the 12 mags as in F00. Integrity `ok`.
- Output: `evidence/f02.txt`.

### F03 Two client TUIs on one config (19:00–19:03)
- **F03.1–2:**
  - CA (150x42) and CB (120x36) were started in the same second on the same config. In both I opened Ingest, picked the A7 III and ServalTest, and pressed Enter on Location five times, with each key sent to CA and CB in turn.
  - Every time, both showed the picker, starting at `▶ Lake-Natron`. Neither showed "cannot replace" (`cap-f03-picker-*`).
- **F03.3:** afterwards the config folder had no `.locations.cache.*.tmp` or `.people.cache.*.tmp`.
- **F03.4, serve stopped:** CB showed "◐ server up, committer down", and the picker listed all five names (`cap-f03-offline-picker-120x36`). In this state the client can still read the lists, so I repeated the test with CB cut off.
- **F03.4, CB cut off (stand-in `ssh`, see the rules section):** CB showed "○ server offline", and the picker still listed the five cached names (`cap-f03-unreachable-picker-120x36`). CB was then restarted normally.

### F04 Client screens
- **F04.1:** the first frame at both sizes, captured 0.3 s after start, reads "Dashboard · refreshing… ○ connecting…" (`cap-f04-first-frame-*`).
- **F04.2 (120x36):**
  - The keys line is `←→ pane · Enter pick · n new temp · r rescan · p PULL · o prepare · c clean · y sync · l log · F1 help · Esc dashboard`, which is 119 columns and fits.
  - Operator reads `(not set)  ▾`.
  - F1 adds "(an operator not on the list: leave it not set and say who in Notes)" (`cap-f04-ingest-*`).
- **F04.3:**
  - Recent activity at both sizes reads "Mag 2011-05-01 Lake-Natron VG20 committed on the server …". There is no "Mag mag".
  - Long lines wrap onto the next row from the line's left edge, and nothing is cut at the right edge (`cap-f04-dashboard-*`).

### F05 A typed card path and the Targets line (19:04–19:06)
- **F05.1:** in CB I typed `<image folder>/Sony-ILCE-7M3`. The Card pane shows `Dump status  ● files match an ingested mag`, not "not checked (typed path)" (`cap-f05-typed-path-120x36`; note A).
- **F05.2:**
  - I picked ServalTest, Serengeti and Anna W Kirui; the pull bar showed `folder 20261127_Serengeti_A7III_video_…`.
  - `p` asked "Already dumped: the files on this card match a mag ingested here from another volume … [Enter Pull again as a new mag]" (`cap-f05-redump-question-120x36`).
  - Enter pulled it: `20261127_Serengeti_A7III_video_85b81c36-f162-42ff-88c4-d2c5edbc7c84`, committed at 19:05:50. On serval it has `location: Serengeti`, `kind: video`, `camera_operator: 418b1468…` and `primary_project: 7d8c3dda…`, and it shows as `2026_11_27_ServalTest_A7III_Mag13`.
- **F05.3:** CB's Targets went from "11 on server" to "12 on server" at 19:05:52. CA, open on Ingest with no key pressed, showed 12 at 19:05:53 (`evidence/f05.txt`).

### F06 A scanned card is not a drive
- With `MAGVAULT_SCAN_ROOTS` on the image folder, 1 Detected lists 7 cards and not PMHOME.
- Targets still offers `[ ] USB drive  Sony-FX6-PMHOME · not prepared (a folder, not a drive)`, at both sizes (`cap-f06-detected-150x42`, `cap-f13-client-detected-targets-120x36`).
- PMHOME holds only `PMBP/LICENSE/*` (no camera layout), so `find_cards` does not take it as a card. The command line agrees: it needed `--camera` in the last run.
- The fix in `ee84452` leaves detected cards out of the drive list. Its commit message says that in the last run PMHOME "was a card in 1 Detected and also a field-set drive". That is not what happened: the last run also showed "7 card(s) detected", with PMHOME only under Targets.
- My finding 16 ("a volume … both a card and a field-set drive") described the problem wrongly, and the fix followed that description. See new finding 4.

### F07 Server lists popup (19:07–19:08)
- **F07.1 (both sizes, as the producer):** in the Project manager, `l`, then `r` on Lake-Natron.
  - The question shows inside the popup: "Retire Lake-Natron? … y retire · n / Esc keep it".
  - `n` keeps the popup open with "Lake-Natron not retired; nothing sent". serve logged nothing, and the list is still "5 in use, 1 retired" (`cap-f07-retire-*`).
- **F07.2:**
  - PA was open on People. In another shell, `magvault people correct "John Smyth" "John Smith"` gave "person John Smyth is now John Smith".
  - After two Tabs, PA shows "John Smith". It does so again after Esc and `l` (`cap-f07-after-tab-150x42`, `cap-f07-reopen-150x42`), and PB shows it too.
  - The name was then corrected back to "John Smyth".
- **F07.3:** as `magvault`, Settings' keys line at both sizes is `↑↓ move · Enter edit · Ctrl+S save · r reload from disk · Ctrl+L lists · F1 · Esc dashboard` (`cap-f07-settings-*`).

### F08 Project manager and Library
- **F08.1 at 150x42:**
  - ServalTest shows 4 log lines, then "… 4 older line(s): magvault projects show <name>", then "Mags (13)" with the list, which is cut after Mag11 (`cap-f08-pm-servaltest-150x42`).
  - The project has 13 log lines (`project_log`), so "4 older" is wrong (new finding 2).
- **F08.1 at 120x36:** the 4 log lines wrap over 18 rows, the pane ends after the "… older" line, and "Mags (13)" is not on screen (new finding 1).
- **F08.2 at 150x42:** the Library reads `2026_11_27 FX6 Mag03`, `2026_11_27 A7III Mag13`, `2026_11_27 CX350 Mag01`, and so on, with day and camera whole.
- **F08.2 at 120x36:** it reads `2026_11_27…III Mag13`, `2026_11_27…350 Mag01` and `2011_05_01…G20 Mag05`, so the camera is cut (new finding 3).
- **`d`:** it shows the folder names, cut (`20261127_Se…44cf02a8e5` at 150x42), and `d` again goes back (`cap-f08-library*`).

### F09 Command line (19:08–19:09)
- **F09.1:** `magvault mags --project ServalTest` lists the 13 mags in display-name order (`2011_05_01_…_Mag05` … `2026_11_27_ServalTest_FX6_Mag03`).
- **F09.2:** `magvault encoder` lists 10 jobs and ends "… 2 older finished job(s): magvault encoder status --all". That command lists all 12 jobs.
- **F09.3:** on claude_vm, `magvault locations` ends "5 location(s), synced 21/12/2026 21:09". An offline ingest with `--location Nowhere --no-sync` refuses with "(this client's list, synced 21/12/2026 21:09: connect and sync for the server's)", rc 1, and nothing was copied. Both use local time and the configured `date_format: DD/MM/YYYY`.
- **F09.4:** `magvault init --config /home/magvault/config` as `magvault`, rc 0.
  - Each kept profile's note says what differs. The 10 camera profiles say "differs from the shipped … in comments or spacing only; replace it by hand to take the new one", and the 2 encoder profiles say "… in notes".
  - The config's hash is unchanged (`evidence/f09-init.txt`; note C).

### F10 Staging when the server lacks a mag (19:09)
- **Setup:** I copied the staged `20240717_Serengeti_FX6_video_0e9c6564…` to `20240717_Serengeti_FX6_video_480117f6-47b4-4c28-b05d-954bd38819b6` and added that name to `.magvault/synced`.
- **`magvault staging`:** "… marked synced, but the server does not have it now (cleared there?): staging is the only copy besides the card; never removed".
- **`magvault staging clean`:** "kept … (marked synced, but the server does not have it now …)", "0 removed".
- **`magvault staging clean <folder> --yes`:** "error: … marked synced, but the server does not have it now (cleared there?) …", rc 1, and the folder is still there.
- **Undone:** the copy is removed, and the synced list is byte-identical to before (`evidence/f10.txt`).

### F11 Temps let go at sync; sync refreshes the caches (19:10–19:13)
- **F11.1:**
  - In the client TUI (120x36) I pressed `n` and created "New temp project": Name `P-LetGo`, frame rate 25 fps. Result: "P-LetGo (T)".
  - I pulled the VG20 card (after the already-dumped question) with Location Lake-Natron and the Server target off, so the pull bar read "server later (mag stays pending)". The mag is `20110501_Lake-Natron_VG20_video_9ac3e27c-c5f7-431e-af9b-2526a68574e8`, pending.
  - The project then reads "Temp · local · locked (mags assigned…)". `e` is refused with "cannot be edited here: locked: 1 mag(s) assigned here…".
- **F11.2:** I moved that folder out of staging.
- **F11.3:**
  - `magvault sync` gave "0 synced, 0 failed", and the log has `temp project P-LetGo: mag 20110501_Lake-Natron_VG20_video_9ac3e27c-… is no longer on this client; let go`. `temp-projects.txt` now lists P-LetGo with no mags (and P7-Temp too).
  - In the TUI the dropdown shows "P-LetGo (T) · requires 25 fps · local (e edit, Del delete)", the pane says "Temp · local · e edit · Del delete", and `e` opens "Edit temp project" (`cap-f11-temp-free-edit-120x36`). I cancelled with Esc.
- **F11.4:**
  - I moved the folder back and ran `magvault sync`: "1 synced". The log says "committed on the server" and "magcard now names it 2011_05_01_P-LetGo_VG20_Mag01".
  - serval lists `9a73e810-… P-LetGo (T) requires 25 fps`, and `magvault mags` has `2011_05_01_P-LetGo_VG20_Mag01  warm  P-LetGo (T)`.
- **F11.5:**
  - `projects.cache` and `requirements.cache` were rewritten at 21:12:28 local (19:12:28 UTC), at the start of that sync.
  - They did not yet list P-LetGo, which reached the server later in the same sync. They did once the next client started (new finding 5).
- Output: `evidence/f11.txt`.

### F12 The CX350's frame rate (record only)
- **magvault:** the Project manager shows CX350 Mag01 as `12.5i/25i/…`, and the last run showed `12.500i` in the card summary. `magvault mags show 2026_11_27_ServalTest_CX350_Mag01` lists the 4 clips but no frame rate.
- **ffprobe:**
  - `CONTENTS/AVCLIP/001GW5GN.MXF`: h264 1920x1080, `field_order=tt`, `r_frame_rate=25/1`, `avg_frame_rate=25/2`. ffprobe warns "could not resolve material track strong ref".
  - `PRIVATE/AVCHD/BDMV/STREAM/00000.MTS`: h264 1920x1080, `tt`, `r_frame_rate=50/1`, `avg_frame_rate=25/1`.
  - The two `PRIVATE/PANA_GRP/…/A039C00[12]_261127_L34B.MOV`: hevc 3840x2160, `r_frame_rate=50/1`, `avg_frame_rate=50/1`.
- **Clip XML:** `CONTENTS/CLIP/001GW5GN.XML` has `<FrameRate>50i`.
- **So:** `12.5i` matches only the MXF's `avg_frame_rate` 25/2 with interlaced field order. It matches neither the MXF's `r_frame_rate` 25/1 nor the clip XML's 50i (25 frames, 50 fields). See new finding 6. Output: `evidence/f12.txt`.

### F13 Screen tour and end state (19:14)
- **End state:**
  - `magvault 0.1.0 (d183c52)`, schema 10, integrity `ok`, `foreign_key_check` empty.
  - 14 mags (13 ServalTest, 1 P-LetGo), 3 projects (Unassigned, ServalTest, P-LetGo (T)), 30 clips, 13 encoder jobs, all done. The queue is running.
  - The lists are as in F00. serve is active (pid 1166705).
  - The sha256s are as installed, and `/etc/sudoers.d/` is unchanged.
  - The database folder holds only `magvault.sqlite`.
- **claude_vm:** all my tmux sessions are closed, and the eight images are unmounted and detached.
- Output: `evidence/f13-end.txt`.

## Screen review (§11)

Every capture was read in full; `index.md` lists them. Captures at both sizes:
- the client first frame, Ingest, the dashboard, the Location picker (two clients at once, and offline), the typed-path dump status, the redump question, Targets after a pull, the temp project form and its editor;
- on the server, the lists popup (the retire question, cancelled, People after a correction) and Settings;
- the Project manager and the Library.

What the review found:
- At 120x36 the Project manager's mags and the Library's camera are cut (new findings 1 and 3).
- The client keys lines fit at both sizes.
- No key that is shown fails, and no working key was found missing from a keys line.
- The offline picker's footer still says "the server's list only" while the client is offline (new finding 8).

## New findings

1. **Project manager, 120x36: the mag list is still below the pane.** Four log lines wrap over 18 rows at that width, so "Mags (13)" is not reached. At 150x42 the list is cut after 11 of 13. The pane does not scroll.
   - *Fix:* fewer log lines when the pane is narrow (for example 2), shorter log lines in the pane (the display name instead of the folder name), or a scrolling pane.
2. **The "… N older line(s)" count is wrong, and the command it names does not show them.**
   - The pane loads the latest 8 log lines, shows 4, and says "4 older", but ServalTest has 13. `magvault projects show ServalTest` also prints only the latest 8, with no "more" line.
   - The hint prints a literal `<name>`.
   - *Fix:* count the project's lines in the database, give `projects show` an `--all` (or say how many are left out), and put the project's name in the hint.
3. **Library, 120x36: the camera is cut** (`2026_11_27…III Mag13`, `…350 Mag01`, `…G20 Mag05`). With `d`, the folder names are cut to `20261127_Se…44cf02a8e5`, losing the location.
   - *Fix:* narrow the state column or the gaps, or cut from the middle of the day rather than the camera. For folder names, keep `<day>_<location>` and the start of the UUID.
4. **The FX6 PMHOME image is still offered as a USB drive** under `MAGVAULT_SCAN_ROOTS`. It is not a card in 1 Detected, because it has no camera layout.
   - My finding 16 in the step 7 rerun report described this wrongly ("both a card and a field-set drive"), and the fix in `ee84452` followed that description.
   - This affects only test setups that use scan roots.
   - *Fix:* under scan roots, do not offer a folder that is a mounted card image (a loop device) as a drive. Or decide that this is expected, since PMHOME holds no media.
5. **Sync refreshes `projects.cache` and `requirements.cache` before it commits the mags.** A temp project that reaches the server in that sync is missing from the caches until the next refresh.
   - *Fix:* refresh the caches after the commits (or again after them).
6. **The CX350 MXF frame rate is taken from `avg_frame_rate`** (25/2 = 12.5, interlaced), where ffprobe could not read the material track. The clip's own XML says 50i.
   - *Fix:* for MXF, prefer `r_frame_rate` with the field order (25 frames, so 50i), or the clip XML's `FrameRate`. Treat an `avg_frame_rate` that is half of `r_frame_rate` as unreliable.
7. **serve without a database is restarted by systemd every 5 s**, and each try logs the same ERROR (3 lines in 14 s here). It would go on until someone acts.
   - *Fix:* exit with a dedicated status and add `RestartPreventExitStatus=` for it in the unit, so one clear ERROR stays the last word.
8. **The client picker's footer says "the server's list only" while offline.** *Fix:* offline, say "this client's list, synced <time>", as the command line does.
9. **`magvault mags show` runs a long clip path into its state column:** `…A039C001_261127_L34B.MOV320p ready`. *Fix:* size the path column to the longest path, or put two spaces before the state.
10. **The Library lists a project's mags in no clear order** (FX6 Mag03, FS7 Mag09, A7III Mag13, A7III Mag04, …), while `magvault mags` now sorts by display name. *Fix:* use the same order.

## Notes (not findings)

- **A.** In F05 the typed A7 III shows "● files match an ingested mag" and not the plan's "● 2 copies · on server". The images were mounted at a new path in this run, so the client matches the card by its files and not by its volume. The question that follows ("…from another volume (an image or copy of this card)") says the same.
- **B.** `magvault mags --project ServalTest` and plain `magvault mags` are sorted by display name. Plain `mags` lists the P-LetGo mag last, after ServalTest.
- **C.** In F09.4 no kept profile differs in its keys, so the "… in gammas, short_name" form of the note was not seen. The notes name comments or spacing, and notes.

## sha256s

- `magvault` at `d183c52`: `2f2569e51fe5d269ce114e6153c013b056bceceb4d5dabdd6e97a1096a51bd7f` (build, `/usr/local/bin`, running serve, client).
- `magvault-helper`: `f3958def4a25bfe878690313a7d608e5674d25c17885468cfaa2b45d1f4808e3`.
- Backed-up `magvault` at `9cf7dc3`: `cb273cc045298ccc50bc4065d2eac5a7cc3a682fe5d73eac0d25c1570707b1d9`.
- Database backup: `b03510cd083cf8e897136d6319293c8455ff05a790b5ed48cf62cd63adf1367c`.

## Secret search

The report and every file under `assets/phase7-step7-fixes-serval-d183c52-20261221/` were searched for passwords, private keys, tokens and key lines (`password`, `passwd`, `secret`, `token`, `BEGIN … PRIVATE`, `ssh-ed25519`, `ssh-rsa`, `api[_-]?key`, and long base64 runs). The only hits are:
- the words in this paragraph;
- "No password was typed";
- the `/etc/sudoers.d/` file name `serval-test-nopasswd`, which holds no secret.

No password, key or token is in the report or the captures.
