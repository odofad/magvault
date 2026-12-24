# Phase 7 step 7 at `9cf7dc3` on **serval**, 2026-12-21 (rerun)

- **Status:** **PASS with findings.** No blocking FAIL. S00–S11 and S14 PASS. Three non-blocking FAILs, all display only:
  - S10.2 at 120x36: two client TUIs on one config race on the list caches (finding 1).
  - S12.1: the Project manager's mag list cannot be seen at the test sizes (finding 4).
  - S12.4: the client's plain wording reads "Mag mag …" (finding 3).
- **Machines:** server serval; client claude_vm. No other host was used.
- **Date:** 2026-12-21, 13:48–14:27 UTC (15:48–16:27 SAST). All times below are UTC.
- **Tester:** Claude on claude_vm. Every step was run and checked directly.
- **Commit:** `9cf7dc3d82d568ae0923c742e6d38fd8b5de9358` (head of `main`; it includes `97d5108` and `d8fe3e7`). Before: `870d8db`, schema 10, from the first run that stopped at S04.1.
- **Plan:** `docs/tests/plans/phase7-step7-serval-20261221.md`, with its section "The rerun (after 870d8db)".
- **Evidence:** `docs/tests/assets/phase7-step7-serval-9cf7dc3-20261221/`. The screen captures are `cap-*.txt` there (see `index.md`). The command output is in `evidence/`.
- **Backup:** `/home/magvault/backup-20261221-pre9cf7dc3/` on serval and the snapshot `wildraid/magvault/db@pre-9cf7dc3` (13:48).

## Rules kept, and the slips

- Not touched: wildraid's drives (apart from S00's snapshot and normal magvault data), the old pool zmag, the OS disks, orphan mag folders, sshd, `~magvaultclient/.ssh/authorized_keys`, WireGuard, `/etc/multipath.conf`, sdm, sdo, Z1Z91EMK, elever, dora and the production hosts.
- **No `zpool` command of any kind was run in this rerun.** No `zfs destroy`, `rollback` or `receive -F`. zmag-02 was not used. The only zfs commands were S00's snapshot and a read-only `zfs list` of `wildraid/magvault` in S01 and S14.
- `/etc/sudoers.d/` was recorded in S01 and S14 (the same 8 files, same times) and not changed.
- No code, `path.conf` or `magvault.conf` was changed. No file mode was changed by hand.
- The eight card images were opened read-only only (`losetup -r`, `mount -o ro`) and detached at the end. The FS7 copy used on serval in S09.3 was opened read-only and deleted afterwards.
- No password was typed. No sudo popup appeared.
- S07 deleted only what S07 and the rerun section name (details under S07).
- **Slip 1.** In S07 I ran `magvault init` without `--config`, and it failed ("init needs --config <dir>"). I started serve anyway, and serve created the new database itself (finding 11). Then `magvault init --config /home/magvault/config` ran cleanly. Nothing was lost; the order of events is in `evidence/s07.txt`.
- **Backup beyond the plan.** The plan says the database needs no backup. §10 asks for the sqlite3 `.backup` and the `db@pre-<commit>` snapshot, so both were made.
- **Deviations, each noted at its step:**
  - Every image had already been ingested in S08, so S10.3 pulled the A7 III card again (confirmed through the TUI's own "Already dumped" question), and S11 used `--force`.
  - For S10 the client TUI was started with `MAGVAULT_SCAN_ROOTS` pointing at the folder holding the image mounts, so that it detects them as cards.
  - S12.1 has an extra capture at 150x75 to see the Project manager's mag list (finding 4).

## Result

| Step | Result |
|---|---|
| S00 Backup | **PASS** |
| S01 Start state | **Done** |
| S02 Build, install, schema 10 | **PASS** |
| S03 Reconcile adds the card keys once | **PASS** (all `ok` on the first pass, as the rerun section expects) |
| S04 The lists on the command line | **PASS** |
| S05 The lists in the server TUI | **PASS** (findings 8, 9, 17) |
| S06 The client's copy | **PASS** (S06.1 plan wording, note A) |
| S07 Clear serval's test data | **PASS** (slip 1; findings 11, 18, 19) |
| S08 Ingest on the command line, every image | **PASS** |
| S09 Ingest without `--yes`, and the refusals | **PASS** |
| S10 Ingest in the client TUI | **PASS** at 150x42 and with one client at 120x36. **FAIL (non-blocking)** in S10.2 with two clients (finding 1). Findings 2, 12, 13, 14, 15 |
| S11 An offline client | **PASS** (finding 10) |
| S12 The new names elsewhere | 12.2, 12.3 **PASS**. 12.1 **FAIL (non-blocking)** for the Project manager (finding 4); the rest PASS with finding 5. 12.4 **FAIL (non-blocking)** (finding 3). Findings 6, 7 |
| S13 Screen tour | **Done**; every capture reviewed |
| S14 End state | **Done** |

## Evidence

### S00 Backup (13:48)
- `/home/magvault/backup-20261221-pre9cf7dc3/` holds `magvault` (sha256 `acc0f03a…`, `870d8db`) and `magvault-helper` (`f3958def…`), `config/`, `etc-magvault/`, and the serve unit with its override.
- It also holds `magvault.sqlite`, made with sqlite3 `.backup`: integrity `ok`, schema 10, sha256 `231eed49d750e5c8ddac6dbf933a9e84003f414fc977aa8b8855629f2a4917a0`.
- Snapshot `wildraid/magvault/db@pre-9cf7dc3`.

### S01 Start state (13:48)
- `magvault 0.1.0 (870d8db)`, schema 10: 11 mags, 5 projects, 26 clips, 18 jobs. The queue was running.
- `/etc/sudoers.d/`: `README`, `llm_runner`, `llm_runner_reset`, `llm_runner_setup`, `magvault-test` (`magvault ALL=(root) NOPASSWD: ALL`, 2026-12-20 19:19:42), `magvault-zmag`, `serval-test-nopasswd`, `zfs`.
- `config/locations.txt` and `people.txt` from the first run were still `0640 magvault:magvault`.
- Data: `mags` 1.5 GB, `proxies` 5.2 MB, `bins` 42 KB. root_golden at 15.06%.

### S02 Build, install, schema 10
- Built on serval from 13:48:19 to 13:53:57 (5 min 37 s), rc 0, no warnings. Installed at 13:54:05, and serve restarted (pid 1074132).
- `magvault` sha256 `cb273cc045298ccc50bc4065d2eac5a7cc3a682fe5d73eac0d25c1570707b1d9`: the same in the build, `/usr/local/bin`, `/proc/<pid>/exe` and the client's copy.
- `magvault-helper` sha256 `f3958def4a25bfe878690313a7d608e5674d25c17885468cfaa2b45d1f4808e3`, unchanged since `870d8db`.
- `magvault 0.1.0 (9cf7dc3)`; `status --check` gave `ok`.
- Schema 10 and `foreign_key_check` empty. The plan's primary-project query gives 0. All 11 mags have a primary project; location, kind and operator are empty.
- No upgrade line was logged, as the rerun section expects.
- After the restart, `config/locations.txt` and `people.txt` are `0640 magvault:magvault-producer`, and `magvault-producer` can read them (the fix in `97d5108`). serve's groups are 44 991 1001 1002 1003.

### S03 Reconcile, then the rerun's list reset (13:54)
- `reconcile --all`: all 11 `ok` on the first pass. No card was rewritten and no new backup was made.
- As the rerun section says, I stopped serve, deleted `config/locations.txt` and `config/people.txt`, and started serve again (13:54:30). They held Maasai-Mara and Anna Kirui from the first run. The `.results` lists were then empty (header only).

### S04 The lists on the command line (13:54:34), as `magvault-producer`
- **Adds:** "Maasai Mara" became `Maasai-Mara`; `Ngorongoro-Crater`, `Serengeti` and `Test-Retire` were also added.
- **Refusals:**
  - `maasai-mara` was refused by serve ("on the list") with a WARN in the log.
  - `Mara/North` was refused locally because of the `/`.
  - The 25-character name was refused locally (longer than 24).
- **Retire:** `retire Test-Retire --yes` gave "…retired; mags that have it keep it". Adding it again was refused, since retired names are not reused. The list ends with "3 in use, 1 retired".
- **People:**
  - Anna Kirui is `418b1468-f4e9-4d3e-8dec-5408deb397b2` and John Smith is `ff0ee722-d487-4bc6-96db-5d8eb6682c2e`.
  - `john smith` was refused by serve; `Anna_K` was refused locally.
  - `correct` to "John Smyth" kept the id.
- **Admin (S04.7):**
  - The listings work.
  - `add Serengeti` was refused, with a WARN naming magvault.
  - The corrections "John Smyth" → "John Smith" → "John Smyth" were logged as magvault.
- **Log and files:** one INFO `lists` line per change and one WARN per serve refusal. The files are `0640 magvault:magvault-producer`.
- Output: `evidence/s04.txt`.

### S05 The lists in the server TUI (13:55)
- **S05.1:** producer, Project manager, `l` opens "Locations and people".
  - Test-Retire is drawn dimmed (colour 8) as `retired`, and Tab shows People.
  - The keys line has `l lists` at both sizes.
- **S05.2:** `a`, "Olduvai Gorge", Enter gives "location Olduvai-Gorge added". Pressing `l` again shows "4 in use".
- **S05.3:** `r` on Olduvai-Gorge asks "Retire Olduvai-Gorge? It leaves the pickers and is never taken again…". `n` sends nothing (no log line), but it closes the whole popup with no status line (finding 8).
- **S05.4:** `c` prefills "Anna Kirui"; I changed it to "Anna W Kirui".
  - Result: "person Anna Kirui is now Anna W Kirui". The id `418b1468…` is kept, with one INFO line at 13:56:11.
  - The 120x36 popup, opened before the rename, still showed the old name (finding 17).
- **S05.5:** admin Settings, Ctrl+L opens the same popup.
  - The Settings F1 names Ctrl+L, but the Settings keys line does not (finding 9).
  - The Project manager F1 names `l` and F2 About.

### S06 The client's copy (13:57)
- `magvault locations` on the client, with no caches yet, printed the four names and "4 location(s), synced 2026-12-21 15:57". It fetches whenever the server answers (`src/cli/lists.rs:68`), so "no locations yet" appears only offline (note A).
- The sync log has `locations synced: 4 in use` and `people synced: 2`. `magvault locations` lists four (not Test-Retire) and `people` lists two. Both caches start with their version lines.
- `locations add X` and `people add Y` on the client are refused ("locations are added and retired on the server…").

### S07 Clear serval's test data (13:58)
- **Before:** `mags/` had 11 mag folders (370 files, 2,155,411,949 B) plus `.incoming` (serve's spools). `proxies/db/` had 10 mag folders (26 files) and `proxies/hq/` was empty. `bins/` had 3 exports (6 files). `db/` had `magvault.sqlite`. See `evidence/s07-before.txt`.
- **Deleted, with serve stopped:**
  - the 11 mag folders;
  - the 10 proxy folders under `proxies/db/`;
  - the 3 bins;
  - `magvault.sqlite`.
- **Kept:**
  - the roots and their ACLs, including `mags/.incoming` (its own root in `path.conf`), `proxies/db` and `proxies/hq`;
  - `custom_encode`, `events` and `logs`, which S07 does not name;
  - the config with its lists (hash `f8e78ca5…`, unchanged).
- **New database:** see slip 1. serve created the new database at start, and also registered the mounted zmag-02 ("seen for the first time", finding 11). Then `init --config` ran (finding 18).
  - Result: schema 10, integrity `ok`, 0 mags, project Unassigned only. No upgrade or schema line was logged, as the rerun section expects.
- **ServalTest:** re-made in the admin TUI ("real project ServalTest created (requires 25 fps)"), UUID `7d8c3dda-f79c-4391-b880-6b69ce90444d`.
- **Client:**
  - `staging clean <mag> --yes` removed the three old staged mags `042abf48`, `0bea142a` and `113b8bfe`. Its wording "on the server only…" is stale (finding 19). Staging was then empty.
  - The client still lists a local temp project, P7-Temp, as "1 mag not on the server yet (locked)", left from an earlier run (finding 19).

### S08 Ingest on the command line, every image (14:00–14:07)
All eight images were mounted read-only (`evidence/s08-mount.txt`). Project ServalTest. Anna is "Anna W Kirui" (`418b1468…`).

| Image | Location | Operator | Folder | Mag | Clips | Time |
|---|---|---|---|---|---|---|
| Panasonic AG-CX350 | Maasai-Mara | Anna | `20261127_Maasai-Mara_CX350_video_e1940463…` | Mag01 | 4 | 38 s |
| Sony FDR-AX3 (detected AX53) | Ngorongoro-Crater | none | `20261127_Ngorongoro-Crater_AX53_video_aafd189e…` | Mag02 | 3 | 34 s |
| Sony FX6 ACAE-E116 | Serengeti | Anna | `20261127_Serengeti_FX6_video_668d0a2e…` | Mag03 | 2 | 128 s |
| Sony ILCE-7M3 | Olduvai-Gorge | none | `20261127_Olduvai-Gorge_A7III_video_a25b4c7b…` | Mag04 | 1 | 26 s |
| Sony NEX-VG20 | Maasai-Mara | Anna | `20110501_Maasai-Mara_VG20_video_0a7e3094…` | Mag05 | 2 | 27 s |
| Sony PXW-FS5 | Ngorongoro-Crater | none | `20150101_Ngorongoro-Crater_FS5_video_1a698ccd…` | Mag06 | 4 | 48 s |
| Sony PXW-FS7 | Maasai-Mara | Anna | `20261127_Maasai-Mara_FS7_video_9a129a62…` | Mag07 | 3 | 93 s |
| Sony FX6 PMHOME | Serengeti | none | `20240717_Serengeti_FX6_video_0e9c6564…` | Mag08 | 0 (33 files) | 5 s |

- Every summary shows the location, operator, kind and `folder … (fixed for good)` lines before copying.
- **PMHOME:**
  - Without `--camera` it fails ("no camera profile matches this card…").
  - With `--camera sony-ilme-fx6` it fails ("no clips on this card … Pass --allow-empty", rc 1).
  - With `--allow-empty` it is ingested, kind `video`.
- **Cross-check:** the server cards, the staged cards and the database agree on `location`, `kind`, `camera_operator` (the id or empty) and `primary_project` (`7d8c3dda…`) for all eight (`evidence/s08-server.txt`, `s08-staged.txt`).
- **Model hints:** the AX3 gives `FDR-AX53` (expected) and the FX6 gives `ILME-FX6V`. The CX350's frame rates include `12.500i` (note B).

### S09 Ingest without `--yes`, and the refusals
- **S09.1 (tmux, A7 III, no `--location`, no `--yes`):**
  - The location menu offers 1–4 (Maasai-Mara, Ngorongoro-Crater, Olduvai-Gorge, Serengeti), with no Test-Retire, and the prompt "number (Enter: none)". I picked 4.
  - The operator menu offers "1 Anna W Kirui", "2 John Smyth" and "3 not on the list (say who in Notes)". I picked 2.
  - The summary shows Serengeti, John Smyth, `video` and `20261127_Serengeti_A7III_video_ae1a71a4…`, plus the "already dumped" warning.
  - I answered `n`: "error: cancelled; nothing was written". Nothing was staged or sent. Captures `cap-s09-1-*`.
- **S09.2:**
  - `--yes` without `--location` gives "--yes needs --location <name> (see `magvault locations`)".
  - `--location Test-Retire` and `--location Nowhere` give "is not on the locations list; see `magvault locations`".
  - `--operator Nobody` gives "camera operator "Nobody" is not on the people list; see `magvault people`".
  - All return rc 1, and staging still held 8 mags.
- **S09.3 (on serval, 14:09:48):**
  - I used a copy of the FS7 image (sha256 `f4e8e70c…`), mounted read-only.
  - `--location Serengeti --yes` made `20261127_Serengeti_FS7_video_31133ffc-0133-4099-ac64-3e4c08bcbb69` in 36 s, and a 320p job was queued. The copy was then unmounted, detached and deleted.
  - The server did not warn that the files match an earlier mag (note C).

### S10 Ingest in the client TUI
- **S10.1:**
  - The Details pane has `Location (pick one)` and `Operator (not set: say who in Notes)`, and the ticks show `✗ location`.
  - With ServalTest picked, `p` gives "Pull needs: location" and "Next: Still needed: location.", and the pull bar shows `folder 20261127_?_A7III_video_…`.
  - Captures: `cap-s10-pull-no-location-*`.
- **S10.2 with two clients:**
  - CA (150x42) and CB (120x36) ran on the same client config.
  - At 150x42 the picker lists the four names with "the server's list only · Enter pick · Esc cancel" (`cap-s10-location-picker-150x42`).
  - At 120x36, Enter on Location gave "No locations on this client's list (cannot replace locations.cache: No such file or directory (os error 2))" (`cap-s10-location-race-120x36`).
  - It failed again after a restart with the two started 10 s apart. Pressing Enter again does no file I/O (strace, `evidence/s10-strace.txt`) and shows the stored error.
  - `locations.cache` itself was intact. This is finding 1.
- **S10.2 with one client:**
  - With CB running alone at 120x36, the picker works (`cap-s10-location-picker-120x36`).
  - Location: I picked Olduvai-Gorge.
  - Operator: the picker shows "Anna W Kirui", "John Smyth" and "not on the list (say who in Notes)" (`cap-s10-operator-picker-120x36`). I picked John Smyth.
- **S10.3, first attempt:**
  - The pull bar shows `folder 20261127_Olduvai-Gorge_A7III_video_…`, with "Ready: press p to pull" (`cap-s10-ready-120x36`).
  - The card came from a typed path, and `p` failed: "already dumped: this card was ingested here as mag mag 2026-11-27 Olduvai-Gorge A7III … pass --force to do it anyway" (`cap-s10-pull-end-120x36`). This is findings 2 and 3. Nothing was copied.
- **S10.3, second attempt:**
  - I restarted CB with `MAGVAULT_SCAN_ROOTS=<image folder>`. The cards are then detected, each with "● 2 copies · on server".
  - I picked the A7 III, ServalTest, Olduvai-Gorge and John Smyth, then pressed `p`.
  - The question "Already dumped … Pulling again makes a second mag of the same files. [Enter Pull again as a new mag] · Esc Cancel" appeared (`cap-s10-redump-question-120x36`), and I pressed Enter.
  - 14:19:33–14:19:56: `20261127_Olduvai-Gorge_A7III_video_0633749d-d09d-4155-b3f4-80f23f86eaa5` was committed.
  - On serval, the card and the database have `location: Olduvai-Gorge`, `kind: video`, `camera_operator: ff0ee722…` (John Smyth) and `primary_project: 7d8c3dda…` (`evidence/s10.txt`). Its display name is `2026_11_27_ServalTest_A7III_Mag10`.
- **S10.4:** F1 on Ingest names "location, operator" under 4 Details and "Before a shoot: docs/sop/field-shoot.md (the locations and people lists synced today; the folder name is fixed for good)" (`cap-s10-ingest-help-120x36`, `cap-s13-client-ingest-help-150x42`).

### S11 An offline client (14:20–14:22)
- **S11.1:**
  - VG20 with `--location Maasai-Mara --operator "Anna W Kirui" --no-sync --force --yes` (forced: dumped in S08).
  - The summary says "server … (not contacted: --no-sync; mag stays pending)" and `folder 20110501_Maasai-Mara_VG20_video_85fa7b1b… (fixed for good)`. rc 0, and the mag is pending in staging.
  - It synced later under the same name. On serval it has `location: Maasai-Mara` and `camera_operator: 418b1468…`.
- **S11.2:**
  - With `locations.cache` moved aside, the same ingest gives "error: location "Maasai-Mara" is not on the locations list (never synced: connect to the server and run `magvault sync`; keep the card until then)", rc 1.
  - Nothing was copied: staging still had 10 and `.incoming` was empty.
  - The cache was put back, and its sha256 matched.
- **S11.3:**
  - `magvault-producer` on serval added "Lake Natron", which became `Lake-Natron`.
  - The offline client refused it: "(this client's list, synced 2026-12-21T14:19:56Z: connect and sync for the server's)", rc 1 (finding 10).
  - `magvault sync` then gave "1 synced", and `magvault locations` lists 5.
  - The same ingest then worked: `20110501_Lake-Natron_VG20_video_fde3c99a…`. After a sync it is on serval with `location: Lake-Natron` and no operator.
- Output: `evidence/s11.txt`.

### S12 The new names elsewhere (14:22–14:24)
- **S12.1:**
  - `magvault mags` on the server and the client shows the 12 display names (`2026_11_27_ServalTest_A7III_Mag10` and so on), in an unclear order (finding 7).
  - **Encoder:** both sizes show the display names (at 120x36 without the date), and the selected job shows the folder (`cap-s12-encoder-*`).
  - **Library:** the names are cut to `ServalTest_FX…Mag03` at 150x42 and `ServalTest_…Mag03` at 120x36. `d` changes nothing, although the Library's F1 lists `d details` (finding 5).
  - **Project manager:** the right pane draws the project log first. Its 12 lines push the "Mags (12)" list off the pane at both sizes, and the pane does not scroll (finding 4).
  - At 150x75 (extra evidence only) the list shows `ServalTest_CX350_Mag01 … ServalTest_VG20_Mag12` with camera, frame rate, day and logged count (`cap-s12-pm-mags-150x75-extra`).
  - The client dashboard with `d` on shows the folder names (`cap-s12-client-dashboard-details-150x42`).
- **S12.2:** `reconcile --all` gives all 12 `ok`.
- **S12.3:**
  - `encoder clips 20261127_Olduvai-Gorge_A7III_video_0633749d-…`, `encoder clips 2026_11_27_ServalTest_A7III_Mag10` and `encoder clips 2026_11_27_ServalTest_FS7_Mag07` all list the clips.
  - `magvault encoder` lists only the latest 10 of the 11 jobs (finding 6).
- **S12.4:** the client dashboard reads "Mag mag 2011-05-01 Lake-Natron VG20 committed on the server …" and "(earlier mag mag 2011-05-01 Maasai-Mara VG20)" (`cap-s12-client-dashboard-150x42`). The plan expects `mag <date> <location> <camera>` (finding 3).
- Output: `evidence/s12.txt`.

### S13 Screen tour
The captures are listed in `assets/…/index.md`. Every one was read in full. The tour covers:
- the lists popup at both sizes: Locations, People, typing "Mary O" (cancelled with Esc, nothing sent), and the retire question for Lake-Natron (answered `n`, nothing sent);
- the client Ingest screen with Location and Operator picked and the folder in the pull bar (150x42: `cap-s13-client-ingest-ready`; 120x36: `cap-s10-ready-detected`);
- the Project manager with ServalTest's 12 mags;
- the Library.

### S14 End state (14:26)
- `magvault 0.1.0 (9cf7dc3)`, schema 10, integrity `ok`, `foreign_key_check` empty.
- 12 mags, 2 projects (Unassigned, ServalTest), 27 clips, 11 encoder jobs, all done. The queue is running, as in S01.
- serve is active (pid 1076901). The `/usr/local/bin/magvault` sha256 is `cb273cc0…` as installed.
- **Locations:** Lake-Natron, Maasai-Mara, Ngorongoro-Crater, Olduvai-Gorge and Serengeti in use, and Test-Retire retired.
- **People:** Anna W Kirui (`418b1468…`) and John Smyth (`ff0ee722…`).
- **List files:** `config/locations.txt` and `people.txt` are `0640 magvault:magvault-producer`, and `.results` holds the copies.
- **Mag folders:**
  ```
  20110501_Lake-Natron_VG20_video_fde3c99a-5bfe-4cdf-85f4-d7b9715d573c
  20110501_Maasai-Mara_VG20_video_0a7e3094-f9a1-410e-8606-ac279cb3c7c0
  20110501_Maasai-Mara_VG20_video_85fa7b1b-d52d-4a3e-b4db-1d2e2044428a
  20150101_Ngorongoro-Crater_FS5_video_1a698ccd-0816-4ac8-8ddd-0543e5f574c1
  20240717_Serengeti_FX6_video_0e9c6564-67e6-47a0-b93f-8260d3509fa1
  20261127_Maasai-Mara_CX350_video_e1940463-6a35-4eeb-846b-3997364c4d55
  20261127_Maasai-Mara_FS7_video_9a129a62-4440-4801-ad80-72f0c788a13d
  20261127_Ngorongoro-Crater_AX53_video_aafd189e-9f8a-4706-ad25-b2164fce5c9a
  20261127_Olduvai-Gorge_A7III_video_0633749d-d09d-4155-b3f4-80f23f86eaa5
  20261127_Olduvai-Gorge_A7III_video_a25b4c7b-fce1-411f-8ace-5babb81035cc
  20261127_Serengeti_FS7_video_31133ffc-0133-4099-ac64-3e4c08bcbb69
  20261127_Serengeti_FX6_video_668d0a2e-1253-4ddc-9ca8-bc44cf02a8e5
  ```
- **Duplicates:** three cards were ingested more than once. FS7 is Mag07 and Mag09; A7 III is Mag04 and Mag10; VG20 is Mag05, Mag11 and Mag12. All are left for the next phase, as S14 says.
- **Data:** `mags` 2.0 GB, `proxies` 24 MB, `bins` 8.5 KB, `db` 94 KB; `wildraid/magvault` used 2.86 GB.
- **Client:** staging holds 11 mags (2.3 GB), all on the server and kept until a second backup exists. The eight images are unmounted and detached. All my tmux sessions were closed.
- Output: `evidence/s14.txt`.

## Screen review (§11)

- Every capture was read at both sizes where the plan asks for both. Overlaps and cut text are listed as findings 4, 5, 12 and 16.
- No key that is shown fails. These keys work but are not shown:
  - Ctrl+L in Settings (finding 9);
  - `y sync` and `l log` on the client's Ingest screen, which are in its F1 but not on its keys line (finding 13).
- The lists popup, its retire question and the client's pickers read well at both sizes.

## Findings

1. **Two client TUIs on one config race on the list caches; the error sticks.** (S10.2, display only.)
   - Cause: `src/textfile.rs:183` uses a fixed temp name `.<name>.tmp` and first removes any existing one. When two processes refresh `locations.cache` at once, one deletes the other's temp file, and the other's `rename` fails: "cannot replace locations.cache: No such file or directory".
   - The TUI keeps that error in its state (`src/client/caches.rs:104-135`) and shows "No locations on this client's list (…)" on every Enter until restart, although the cache file is fine.
   - *Fix:* make the temp name unique (pid plus a random suffix), and on a failed refresh fall back to the existing cache. Do not keep the error once a later read works.
2. **A typed card path skips the TUI's dump check, and the pull then ends in CLI advice.** (S10.3.)
   - `dumped_note` (`src/tui/client/app.rs:604`) only looks up detected cards, so a typed path shows "Dump status: not checked (typed path)".
   - The pull then fails with "…pass --force to do it anyway", which the TUI cannot do. A detected card gets the right question instead ("Already dumped … Pull again as a new mag").
   - *Fix:* check typed paths too (`identity_of_path`), and show the same question.
3. **"Mag mag" in the client's plain wording.** (S12.4.)
   - Examples: "Mag mag 2011-05-01 Lake-Natron VG20 committed on the server", "(earlier mag mag 2011-05-01 Maasai-Mara VG20)", and in the S10.3 error, "ingested here as mag mag 2026-11-27 Olduvai-Gorge A7III". The activity lines are also cut at the right edge.
   - *Fix:* the plain name already starts with "mag", so drop the word from the message templates (or from the plain name).
4. **The Project manager's mag list cannot be seen.** (S12.1.)
   - The details pane draws the project log first (`src/tui/server/project_manager/view.rs:88`). With 12 WARN lines, each wrapped over 2–3 rows, "Mags (12)" falls below the pane at 150x42 and 120x36, and the pane does not scroll.
   - *Fix:* show at most the latest 3–5 log lines with "… n more", or put the mags first, or let the pane scroll.
5. **The Library cuts the display names, and `d` does nothing there.** (S12.1.)
   - The mags are shown as `ServalTest_FX…Mag03` (150x42) and `ServalTest_…Mag03` (120x36). The date and camera are lost, so the three VG20 mags look alike. The project name is already the selected project.
   - `d details` is in the Library's F1 but changes nothing, and no folder names are shown.
   - *Fix:* inside a project, drop the project part (`2026_11_27 FX6 Mag03`), and let `d` show the folder name.
6. **`magvault encoder` lists the latest 10 jobs without saying more exist** (11 jobs; CX350's Mag01 job is not shown). *Fix:* add "… 1 older job (`--all`)".
7. **`magvault mags` order.** The rows come in no evident order (Mag03, Mag09, Mag04, Mag10, …). *Fix:* sort by display name, or by project and mag number.
8. **`n` on the retire question closes the whole lists popup with no status line** (S05.3, S13). *Fix:* return to the list and show "not retired; nothing sent".
9. **Ctrl+L is not on the Settings keys line**, although it works and the Settings F1 names it (S05.5). *Fix:* add `Ctrl+L lists`.
10. **Two time formats for the same sync.**
    - The refusal says "synced 2026-12-21T14:19:56Z" (UTC); `magvault locations` says "synced 2026-12-21 16:21" (local).
    - *Fix:* use local time in both, as the other messages do.
11. **serve creates a database when none exists.** (S07, after slip 1.)
    - Started before `init`, serve made a fresh schema-10 database and registered the mounted zmag-02 into it ("seen for the first time"). A missing database file (a wrong `path.conf` or an unmounted dataset) would start silently with an empty catalogue.
    - *Suggested:* serve refuses to start without a database and points to `magvault init`. This needs Wilhelm's decision (question 1).
12. **The client's Operator row is cut at 120x36:** "(not set: say who in Note". *Fix:* a shorter placeholder, for example "(not set)", with the Notes advice in F1.
13. **`y sync` and `l log` on the client's Ingest screen are not on its keys line** (they are in its F1). *Fix:* add them, or shorten the line to fit.
14. **The Ingest Targets line did not update after the pull:** it kept "8 on server, kept" after the ninth mag. A new session showed 11. *Fix:* refresh the staging summary after a pull.
15. **The first frame of the client dashboard says "○ no server configured"** while it is still reaching the server. *Fix:* show "connecting…" until the first answer.
16. **When the cards are scanned from a folder, the FX6 PMHOME card is also offered as a USB drive** ("not prepared (a folder, not a drive)") in Targets. This was seen only with `MAGVAULT_SCAN_ROOTS`, which is meant for tests. *Fix:* do not offer a volume as both a card and a field-set drive.
17. **The lists popup does not refresh.** A popup open in another session kept the old name after a `correct` (S05.4). *Fix:* reload the lists when the popup gets focus, or on serve's results update.
18. **`init` on an existing config keeps profiles that "differ from the shipped" ones.** It says so and keeps them, which is safe. Only noted, so that a stale profile is not mistaken for the shipped one.
19. **Client leftovers after a server wipe.**
    - The local temp project P7-Temp still shows "1 mag not on the server yet (locked)".
    - `staging clean` says "on the server only…" for mags the server no longer has.
    - `magvault sync` did not refresh `projects.cache` and `requirements.cache`; `magvault projects` did.
    - *Fix:* reconcile the client's temp projects and staged mags against the server at sync, and word the clean message from the server's answer.

**Notes (not findings):**
- A. S06.1's "no locations yet" appears only offline. Online, `magvault locations` fetches first (`src/cli/lists.rs:68`). The plan's wording could say so.
- B. The CX350's frame rates include `12.500i`, which is worth a look against the card's metadata.
- C. On the server, `ingest` gives no "already ingested" warning when a copy of a card holds the same files (S09.3). The client warns in that case.
- D. The client's mags on serval are `magvaultclient:magvault-spool 2770`; the one ingested on serval (S09.3) is `magvault:magvault 0755`. This is the same as in earlier runs.

## Questions for Wilhelm

1. Should serve start and create a new database when none is there (finding 11), or refuse and point to `magvault init`?
2. Serval now has three cards ingested more than once (FS7 Mag07 and Mag09, A7 III Mag04 and Mag10, VG20 Mag05, Mag11 and Mag12), because every image had already been used in S08. Keep them for the next phase, as S14 says, or clear them?

## sha256s

- `magvault` at `9cf7dc3`: `cb273cc045298ccc50bc4065d2eac5a7cc3a682fe5d73eac0d25c1570707b1d9` (build, `/usr/local/bin`, running serve, client).
- `magvault-helper`: `f3958def4a25bfe878690313a7d608e5674d25c17885468cfaa2b45d1f4808e3`.
- Backed-up `magvault` at `870d8db`: `acc0f03a…` (full value in `evidence/s00.txt`).
- Database backup: `231eed49d750e5c8ddac6dbf933a9e84003f414fc977aa8b8855629f2a4917a0`.

## Secret search

The report and every file under `assets/phase7-step7-serval-9cf7dc3-20261221/` were searched for passwords, private keys, tokens and key lines (`password`, `passwd`, `secret`, `token`, `BEGIN … PRIVATE`, `ssh-ed25519`, `ssh-rsa`, `api[_-]?key`). The only hits are the words in this paragraph and the `/etc/sudoers.d/` file name `serval-test-nopasswd` with its rule `magvault ALL=(root) NOPASSWD: ALL`, which holds no secret. No password, key or token is in the report or the captures.
