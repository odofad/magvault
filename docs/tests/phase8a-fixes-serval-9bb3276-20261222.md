# Phase 8a fixes retest on serval — 9bb3276, 2026-12-22

Plan: [plans/phase8a-fixes-serval-20261223.md](plans/phase8a-fixes-serval-20261223.md). It retests the 12 findings of `phase8a-library-serval-cc1fcdf-20261222.md` (branch `claude/phase8a-library-serval-cc1fcdf-20261222`).

- **Commit under test:** `9bb3276dc2a1866f88eb6eff514b4a6033ca3169`, the head of `main`. It includes 04c3648 and f736b28. **Before:** cc1fcdf.
- **Hosts:** serval is the server (`magvault` admin, `magvault-producer`); claude_vm is the client.
- **Run:** 2026-12-22, 21:11–21:40 UTC.
- **Captures and evidence:** [assets/phase8a-fixes-serval-9bb3276-20261222/](assets/phase8a-fixes-serval-9bb3276-20261222/index.md).

## Status

**PASS with findings.** No step blocked the run. 10 of the 12 old findings are fixed as the plan describes.

**Non-blocking FAILs (as written):**
- **F09.1:** `bins grant` gives the files of older exports `group:magvault-bins:r-x`, and widens their mask to `r-x`. The plan expects `r--`. The group gets no write, so the main point holds, but execute is added for the group and for magvaultclient. The export-card modes change too. Finding 1.
- **F08 at 120x36:** the P5-close line is cut after "not". It is whole at 150x42. Finding 3.

**SKIPPED:** F09.4, the case where the group is missing. As the plan says, the group was not removed.

## Rules kept

- **Out of bounds:** I kept all of it, as in the phase8a-library plan.
  - No `zpool` command of any kind, and no `zfs` typed by hand.
  - wildraid's drives, zmag, the OS disks, sshd, authorized_keys, WireGuard, multipath, elever, dora and the production hosts were left alone.
  - The `""` folder stays.
  - No card image was mounted, and `losetup -a` on claude_vm is empty.
- **zmag-02:** still imported, ONLINE and mounted, with 3 copies and auto-backup off. The Zmag manager's snapshots view says "no snapshots" (`cap-f11-snapshots`).
- **Deleting:** only `bins/P8a-Fix/<FS5 Mag06 folder>/PRIVATE/XDROOT/Clip/Clip0001.MXF`, deleted as `magvault` in F09.2. The re-export put it back with the same sha256 (`55fe821d…`).
- **Groups and packages:** no group was made and no package installed. `magvault-bins` (gid 1005) stays. No Samba.
- **Sudo:** no step asked for the magvault sudo password, so Esc was never needed. `/etc/sudoers.d/` is only recorded, and it is the same at F00 and F11.
- **ZFS snapshot:** no `db@pre-9bb3276` snapshot was taken (§10 asks for one). The brief forbids `zfs` typed by hand; the sqlite `.backup` is the backup.
- **Secrets:** no password was typed anywhere.

### Slips

- **F01, first build try:** the build script began with `cd /home/magvault/magvault`, which the `serval` user may not enter. The `git` commands failed, and `cargo build` rebuilt the same cc1fcdf tree (`ev/f01-build-try1.txt`). Nothing from it was installed. The second try used `git -C` as `magvault`, checked out 9bb3276 and built it.
- **F11:** I meant to press Esc twice to leave the Library for the dashboard, but `z` reached the dashboard and opened the Zmag manager. It is a read-only view, and its snapshots view (`s`) was used for F11.1. Nothing was sent.
- **F11 WARN filter:** in `ev/f11.txt` the first "ERROR/WARN since install" list still filtered from the cc1fcdf install time (18:24), so it shows that run's expected WARNs. The rerun, appended in the same file, filters from 21:25:18: 0 ERROR or WARN in 22 lines.
- **Old files in serval's `/tmp`:** `/tmp/magvault-f03-1.sh` and `/tmp/magvault-g00.sh` come from older runs and were left. This run left nothing in `/tmp`; it ran its scripts through `ssh serval bash -s`.

### Deviations

- **F02:** both admin TUIs (150x42 and 120x36) were on FS5 Mag06. To make one export, not two, Enter was sent in the 150x42 TUI only, and the 120x36 popup was cancelled. So the 120x36 TUI became a second admin TUI watching an export made elsewhere (finding 4).
- **F03 and F10:** the `c`, `u` and `e` keys were sent in the 150x42 TUI only. The 120x36 TUI was refreshed with `r` and then captured.
- **F03, F09.2 and F10 on one size:** some states have a 150x42 capture only. See `index.md`.

## Steps

| Step | Result | Notes |
|---|---|---|
| F00 backup and start | PASS | backup made; P8a-One and P-Close had no magvault-bins entry |
| F01 build and install (finding 12) | PASS | same sha256 on both hosts and in /proc; `export worker started: 0 mag(s) waiting` once |
| F02 Details follows an export (finding 1) | PASS | queued → copying → done by itself, 3 s after the copy; finding 4 |
| F03.1 `c`: every project (finding 2) | PASS | two rows in Details; `mags show` lists both, Unassigned first (finding 5) |
| F03.2 `u` | PASS | `project   ServalTest (Mag07)` |
| F04 search drives Clips and Details (finding 3) | PASS | |
| F05 producer (finding 4) | PASS | keys gone; legend and note whole at both sizes; nothing logged |
| F06.1 no match (finding 5) | PASS | whole at 120x36; finding 7 |
| F06.2 `d` id (finding 6) | PASS | broken after a `-` at 120x36 |
| F07 rate order (finding 7) | PASS | `25i, 50 fps`, `25i/50 fps`; one rate unchanged |
| F08 old card (finding 8) | PASS at 150x42, **FAIL as written at 120x36** | cut (finding 3) |
| F09.1 grant and older exports (finding 9) | **FAIL as written** (non-blocking) | the group gets in; files `r-x`, not `r--` (findings 1, 2) |
| F09.2 re-export after a delete | PASS | file back, `group:magvault-bins:rwx #effective:r--` |
| F09.3 card mode (finding 11) | PASS | P8a-Fix 640; P8a-One's old card 644 → 654 (by grant), 640 once rewritten |
| F09.4 rc when the group is missing | SKIPPED | as the plan says |
| F10 re-export that changes nothing (finding 10) | PASS | `checking`, then `already there and checked`; no events; finding 6 |
| F11 end state | PASS | |

## Evidence

### F00 (`ev/f00.txt`, `ev/f00-2.txt`, 21:12:47)

- **Backup:** `/home/magvault/backup-20261222-pre9bb3276/`, holding magvault.sqlite (`.backup`, integrity ok, schema 11), magvault (cc1fcdf), magvault-helper, config, etc-magvault and the unit file with its drop-in.
- **Database:** 19 mags, 8 projects, 40 clips, 24 jobs.
- **Exports and bins:** `exports` lists P-Close, P8a-Acl and P8a-One. `bins` shows P5-close as `no card  exportcard.txt cannot be read`.
- **ACLs:**
  - `<bins>` had `group:magvault-bins:rwx` and its default entry.
  - P8a-One, P-Close, their mag folders and files had no magvault-bins entry. The files' mask was `r--`.
- **Card modes:** P-Close, P8a-One and P5-close 644; P8a-Acl 664.
- **Events:** the last file was `…00000057-export-done.txt`.
- **dmesg:** no SATA or amdgpu lines; the last line is [353485.228477].
- **FS7 Mag07:** `project ServalTest`, `rate 50/25i fps`.

### F01 (`ev/f01-build.txt`, `ev/f01.txt`)

- **Build:** 21:19:10–21:25:08 at 9bb3276, rc 0.
- **Install:** at 21:25:18; serve restarted with pid 1645215.
- **sha256 `13815135…`** is the same for the build, `/usr/local/bin/magvault`, `/proc/1645215/exe` and the client binary. All of them report `magvault 0.1.0 (9bb3276)`.
- **Helper:** unchanged, `15623261…`.
- **Log:** `2026-12-22T21:25:19Z INFO export export worker started: 0 mag(s) waiting`. It is the only such line in all logs (`ev/f11.txt`).

### F02 (`ev/f02*.txt`, `cap-f02-*`)

- FS5 Mag06 (232 MB, on no export), `e`, name `P8a-Fix`, Enter at 21:26:47. After that no key was pressed in that TUI.
- **Log:**
  - 21:26:48 export-create, export-add, event 58 export-started;
  - 21:26:50 copying;
  - 21:26:55 copied and checked (24 files, 231990507 bytes), complete;
  - event 59 export-done.
- **Bins:** `.exporting-P8a-Fix` until 21:26:55.5, then `P8a-Fix`.
- **TUI (150x42), captured each second:** `queued` from 21:26:48, `copying` from 21:26:53, `done` from 21:26:58. Done showed 3 s after the copy ended.
- **Second admin TUI (120x36):** it had the same mag open, but the export was not made there. It showed `exports none` from 21:26:47 to 21:28:09, and changed only on `r` (finding 4).

### F03 (`ev/f03-*.txt`, `cap-f03-*`)

- **.1 `c`:** the popup offers Unassigned. The question reads "Copy … to Unassigned? It stays in ServalTest and also joins Unassigned." `y` at 21:28:42: "copied to Unassigned (mag 1 there)".
  - **Details, at both sizes:**

    ```
    projects  ServalTest (Mag07)
              Unassigned (Mag01)
    ```

  - **`mags show`:** `projects Unassigned (2026_11_27_Unassigned_FS7_Mag01), ServalTest (2026_11_27_ServalTest_FS7_Mag07)`. Both are listed, but in the other order from the plan's (finding 5).
- **.2 `u`** in Unassigned: the question says "It is on 0 of this project's exports (their copies stay)". `y` at 21:29:24: "removed from Unassigned (in 1 other project(s))".
  - In ServalTest, Details says `project   ServalTest (Mag07)` at both sizes.
  - `mags show` gives `projects ServalTest (2026_11_27_ServalTest_FS7_Mag07)`, and the card's `# projects` lists ServalTest only.

### F04 (`cap-f04-*`)

`/`, `fx6`, Enter gives "2 mag(s) found": FX6 Mag08 (0/0 clips) and FX6 Mag03 (2/2).

| Cursor on | Clips | Details |
|---|---|---|
| first result, FX6 Mag08 | "no clips" | FX6 Mag08 |
| `↓`, FX6 Mag03 | PDTV-FX6_3985.MXF and PDTV-FX6_3986.MXF | FX6 Mag03 |
| `↑`, FX6 Mag08 | "no clips" | FX6 Mag08 |

This holds at both sizes. Enter on Mag03 opens Mags in ServalTest with FX6 Mag03 selected.

### F05 (`cap-f05-*`, `ev/f05.txt`)

- **Key line, as `magvault-producer`, at both sizes:** `Tab pane · ↑↓ move · / search · d details · r refresh · F1 · Esc dashboard`. It has no e/E, m, c, u or z.
- **Details legend:** `exports and sorting: admin only`.
- **Each of `e E m c u z`:** shows `admin only: you can browse`, whole at both sizes.
- **Log:** 170 lines before and 170 after, so nothing was sent.

### F06 (`cap-f06-*`)

- **.1 `zebra`:** `no match for every word`, whole at both sizes. Details still shows the mag selected before the search (finding 7).
- **.2 `d` on FX6 Mag03:**
  - At 150x42: `mag id`, then `668d0a2e-1253-4ddc-9ca8-bc44cf02a8e5` on one row.
  - At 120x36: `668d0a2e-1253-4ddc-9ca8-`, then `bc44cf02a8e5`.

### F07 (`cap-f07-fs7-*`, `ev/f07.txt`)

FS7 Mag07:
- **Mags pane:** `25i, 50 fps · 0/3 logged`.
- **Details:** `fps       25i, 50`.
- **`mags show`:** `rate     25i/50 fps`.

Other mags:
- A7III Mag04, which has one rate: `50 fps`, unchanged.
- FS5 Mag06: `25, 25i, 50` and `25/25i/50 fps`.

### F08 (`ev/f08.txt`, `cap-f08-*`)

- **`magvault bins`:** `P5-close  —  no card  an old clip-list card (magvault-exportcard/1, before D35): not an export`.
- **Export bins card pane:**
  - At 150x42 the same text is whole.
  - At 120x36 it reads `an old clip-list card (magvault-exportcard/1, before D35): not` and "an export" is missing (finding 3).

### F09 (`ev/f09-*.txt`)

- **.1, 21:35:08, `magvault bins grant` as `magvault`:**
  - It printed `/srv/magvault/bins: the group magvault-bins may read and delete exports (ACL)`, then `5 export(s) already in the bins granted too`; rc 0.
  - **Folders:** P8a-One, P-Close and their mag folders now have `group:magvault-bins:rwx` and `default:group:magvault-bins:rwx`.
  - **Files** (PDTV-FX6_3985.MXF, ascmhl_chain.xml, P-Close's M2U00001.MPG, P8a-Acl's M2U00001.MPG):

    ```
    user:magvaultclient:r-x
    group::r-x
    group:magvault-bins:r-x
    mask::r-x
    ```

    The plan expects `group:magvault-bins:r--`, effective `r--`. The mode bits show it too: files 0640 → 0650, cards 0644 → 0654, and P8a-Acl's 0664 card → 0654 (finding 1).
  - **The 5:** they are the 4 exports plus the old P5-close folder, which grant changed too: its folder got the group rwx, and its card went to 0654 (finding 2).
- **.2, deleting a file:** at 21:35:53 `Clip0001.MXF` (69382704 bytes, sha256 `55fe821d…`) was deleted as `magvault` with `sudo -n -u magvault rm`; rc 0.
  - At 21:36:45, `e` FS5 Mag06 → `P8a-Fix` gave "added again".
  - 21:36:47 `checking … in P8a-Fix`.
  - 21:36:55 `copied and checked (24 file(s), 231990507 bytes)`, complete; event 60 export-done. There was no export-started event.
  - Details went from queued to copying to done by itself.
  - **The new file:** same sha256 `55fe821d…`, mode 0640, source mtime 2015-01-01 00:03:09. Its ACL is `group:magvault-bins:rwx #effective:r--` and `mask::r--`.
- **.3, card modes:**
  - P8a-Fix's `exportcard.txt` and its backup: `640`.
  - P8a-One's old card was 644 at F00 and 654 after grant. F10 rewrote it, so it is now `640` (`ev/f10.txt`).
- **.4:** SKIPPED.

### F10 (`ev/f10.txt`, `cap-f10-*`)

- `e` on FX6 Mag03 → `P8a-One`, 21:38:01.
- **Log:** `added again to P8a-One`; 21:38:05 `checking 20261127_Serengeti_FX6_video_668d0a2e-… in P8a-One`; 21:38:20 `… already there and checked (12 file(s), 726317214 bytes)`. There is no `copying` line and no "is complete" line.
- **Events folder:** no new file. The last file is still 60, F09.2's `export-done`.
- **Folder:** the mag folder keeps its 18:35 mtime; only the card was rewritten (0640).
- **TUI:** showed `queued` (7 s), then `copying` for 15 s while it checked, then `done` (finding 6).

### F11 (`ev/f11.txt`, 21:39:17)

- **Build and database:** 9bb3276, schema 11, integrity ok. 19 mags, 8 projects, 40 clips, 24 jobs, and 4 exports: P-Close, P8a-Acl, P8a-Fix, P8a-One.
- **serve:** pid 1645215, NRestarts 0. The binary and /proc sha256 is `13815135…`. Health ok. path.conf is unchanged.
- **Data from this test:** P8a-Fix stays. FS7 Mag07 is in ServalTest only, as Mag07 (`mags show` and the card).
- **zmag-02:** ONLINE, mounted, 3 copies, auto-backup off, no snapshots.
- **Unchanged since F00:** sudoers.d, and the group magvault-bins. The forged request from the last run is still in `.incoming/.clients/claude-vm/library/`.
- **Log:** 0 ERROR or WARN since the install.
- **dmesg:** 97 new lines (96 audit, 1 kauditd), with no SATA or amdgpu line.
- **df:** bins Used 697 MB; the pool has 1927833190400 bytes available.
- **claude_vm:** the TUIs were quit (EXIT 0) and the tmux server killed.

## Screen review (§11)

- **The old findings 3–6 are fixed on screen:**
  - search results drive Clips and Details;
  - the producer's legend and note are whole;
  - the no-match line is whole;
  - the id wraps.
- **Cut at 120x36:** `cap-f08-p5close-120x36` loses "an export" (finding 3).
- **Stale panes:**
  - `cap-f02-other-tui-later-120x36`: a second TUI keeps `exports none` until `r` (finding 4);
  - `cap-f06-nomatch`: Details keeps the old mag with no result (finding 7).
- **Wording:** `cap-f10-done` and the captures before it show `copying` during a check that copies nothing (finding 6).
- **Tight fit, accepted:** at 120x36 the Details line `clip  XDROOT/Clip/PDTV-FX6_3985.MXF` fills the pane up to the border (`cap-f06-d-120x36`).
- **No other problems:** no overlaps, no keys shown that do nothing, no preselected destructive choice.

## Findings

1. **`bins grant` adds execute to the files of older exports.**
   - *What happens:* `src/library/grant.rs` runs `setfacl -R -P -m g:magvault-bins:rX <export>`. Files there already carry `user:magvaultclient:r-x` and `group::r-x`, inherited and masked to `r--`. So `X` adds execute, and setfacl recalculates the mask to `r-x`.
   - *Result:* the group and magvaultclient get `r-x` on media files and cards, and the mode bits change (0640 → 0650, 0644/0664 → 0654). P8a-Acl's card lost the group's `w`.
   - *Fix:* for files, set `g:magvault-bins:r` and keep the mask, with `setfacl -n` or an explicit `m::r` on files; give folders `rwx` as now. Then check one file in a test.
2. **`bins grant` counts and changes folders that are not exports.** The old P5-close folder (clip-list card /1) got the group ACL, and is counted in "5 export(s)".
   - *Fix:* grant only folders with a readable `magvault-exportcard/2`, and name the others ("P5-close: not an export, left as it is").
3. **The Export bins card pane cuts the old-card line at 120x36**, after "…before D35): not".
   - *Fix:* wrap the line in the card pane, and add a 120x36 screen test for it.
4. **A second TUI does not see an export made elsewhere** until `r`. Here it still showed `none` 74 s after the export was done, while the TUI that made the export updates by itself.
   - *Fix:* refresh the Library's export state on any `export-*` event, or poll while an export the pane shows is not done.
5. **`mags show` lists a mag's projects with Unassigned first:** `Unassigned (…), ServalTest (…)`. Details lists ServalTest, the home project, first, and the plan expects that order.
   - *Fix:* list the projects in the same order everywhere: the first project, then the others by when they were joined.
6. **The Library shows `copying` while a re-add only checks.** In F10 it showed `copying` for 15 s, though nothing was copied.
   - *Fix:* show `checking` (the log's word) until the worker knows it has to copy.
7. **Search with no result:** Details still shows the mag selected before the search (FX6 Mag03).
   - *Fix:* show "no mag selected", as an empty project does.

## sha256

| What | sha256 |
|---|---|
| magvault 9bb3276 (build, /usr/local/bin, /proc/1645215/exe, client) | `13815135f34e3c33bf175d5d559620545ac452eadc5cecdb6b24f7bfc220e484` |
| magvault-helper (unchanged) | `156232619c0e128ebaa7a938aa09e1f4236b0401e42fe765d622925fcb292792` |
| old magvault cc1fcdf (backup) | `75409285582dccb40c14caa56192e45432808c4bf6daa4e4e65adb9213edaf68` |
| magvault.sqlite before (backup, schema 11) | `a9fd6b8efb2cee36ef85dc80749501a803028f10ff2c873fd802c06ad9b6e0ca` |
| /home/magvault/config/path.conf (unchanged) | `c72b6eb69e30174586f6da0eb737f672932486b485ea6de014334da3fe4376ae` |

**Backup:** `/home/magvault/backup-20261222-pre9bb3276/` on serval.

## What stays on serval

- **Export P8a-Fix:** FS5 Mag06, `bins/P8a-Fix/`.
- **ACLs from `bins grant`:** on P8a-One, P-Close, P8a-Acl and the old P5-close (finding 1).
- **Events** 58–60.
- **From earlier runs:** the exports P8a-One, P-Close and P8a-Acl; the project P8a-Closed; the group magvault-bins; the forged request; and the old P5-close folder.

## Secret search

- **What was searched:** this report and every file in the assets folder.
- **Patterns:** `PRIVATE KEY`, `BEGIN OPENSSH`, `AAAAC3NzaC1lZDI1NTE5` (an ed25519 public key body), and `passw(or)?d *[:=] *<value>`.
- **Result:** no matches, except the pattern list in this section.
- **Not checked:** the test machine holds no copy of any real password, so a `grep -F -f <passwords>` was not possible. No password was typed in this run.
