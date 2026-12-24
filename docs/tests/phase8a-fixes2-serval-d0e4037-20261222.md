# Phase 8a fixes2 retest on serval — d0e4037, 2026-12-22

Plan: [plans/phase8a-fixes2-serval-20261223.md](plans/phase8a-fixes2-serval-20261223.md). It retests the 7 findings of `phase8a-fixes-serval-9bb3276-20261222.md` (branch `claude/phase8a-fixes-serval-9bb3276-20261222`).

- **Commit under test:** `d0e40377b1847f2d4832eb7961f60e980c662dd4`, the head of `main`. It includes 89ffc47, 76b79b1 and 0e1e9c9. **Before:** 9bb3276.
- **Hosts:** serval is the server (`magvault`); claude_vm is the client.
- **Run:** 2026-12-22, 23:11–23:27 UTC. The request came through another session, in Wilhelm's own words.
- **Captures and evidence:** [assets/phase8a-fixes2-serval-d0e4037-20261222/](assets/phase8a-fixes2-serval-d0e4037-20261222/index.md).

## Status

**PASS.** Every step G00–G08 passed. There is no FAIL and nothing was SKIPPED. All 7 findings of the last run are fixed. One small new note (finding 1).

## Rules kept

- **Out of bounds:** I kept all of it, as in the phase8a-library plan.
  - No `zpool` command of any kind, and no `zfs` typed by hand.
  - wildraid's drives, zmag, the OS disks, sshd, authorized_keys, WireGuard, multipath, elever, dora and the production hosts were left alone.
  - The `""` folder stays.
  - No card image was mounted, and `losetup -a` is empty.
- **zmag-02:** still imported, ONLINE and mounted, with 3 copies and auto-backup off. The snapshots view says "no snapshots" (`cap-g08-snapshots`).
- **Deleting:** only `bins/P8a-Fix/<FS5 Mag06 folder>/PRIVATE/XDROOT/Clip/Clip0002.MXF`, deleted as `magvault` in G04.1. The re-export put it back with the same sha256 (`3bdac53a…`).
- **Groups and packages:** no group was made, no package installed, no Samba.
- **Sudo:** no prompt asked for the magvault sudo password. `/etc/sudoers.d/` is the same at G00 and G08.
- **ZFS snapshot:** no `db@pre-d0e4037` snapshot was taken, since the brief forbids `zfs` typed by hand. The sqlite `.backup` is the backup.
- **Secrets:** no password was typed.
- **Brief and guidelines:** read again before the start. Neither changed since the 9bb3276 run: the brief is dated 2026-12-20, and `git diff 9bb3276 HEAD -- docs/testing-guidelines.md` is empty.

### Slips

- **G04.1 "done" captures:** my first pick of the "done" captures took the frames from before Enter. I had already deleted the temporary frames. Nothing had been pressed since, so I captured the current `done` state of both TUIs again at 23:20:55, 40 s after the export was done. The order queued → checking → copying → done is in the capture log above and in the server log.
- **G08 WARN list:** the reused end-state script's "ERROR/WARN since install" list in `ev/g08.txt` still filters from the cc1fcdf install time (18:24), so it shows that run's expected WARNs. The recount at the end of the same file filters from 23:18:20: 0 ERROR or WARN.
- **Old files in serval's `/tmp`:** `/tmp/magvault-f03-1.sh` and `/tmp/magvault-g00.sh` come from older runs and are left. This run left nothing on serval outside the test's own data.

### Deviations

Two admin TUIs ran side by side, at 150x42 and 120x36. Keys went to the 150x42 one only, so each action happened once. The 120x36 one was left untouched to watch it refresh by itself: in G04 and G06, and as the plan's "second TUI" in G05. G03 and G07 were driven in both.

## Steps

| Step | Result | Notes |
|---|---|---|
| G00 backup and start | PASS | schema 11; 51 files with the last build's `x` (45 at 0650, 6 at 0654) |
| G01 build, install, schema 12 | PASS | same sha256 on both hosts and in /proc; `schema 11 → 12` once; worker line; same exports |
| G02.1 grant lines | PASS | `4 export(s) …`, `P5-close: not an export (no export card Magvault reads), left as it is`; rc 0 |
| G02.2 ACLs and modes | PASS | the 4 exports' files: `group:magvault-bins:r--`, mask `r--`, 640, no `x`; folders rwx + default; P5-close as in G00 |
| G02.3 grant again | PASS | same lines; ACLs and modes identical |
| G03 old card line (finding 3) | PASS | whole at 150x42, wrapped at 120x36 |
| G04.1 checking → copying → done (finding 6) | PASS | in both TUIs by themselves; log in that order; file back, 640 |
| G04.2 unchanged: checking → done | PASS | never `copying`; no `copying` line; no new event |
| G04.3 card backup says `checking` | PASS | |
| G05 a second TUI sees the export (finding 4) | PASS | queued 3 s after create, done 3 s after done, no key |
| G06 a mag's projects (finding 5) | PASS | Details two rows; `mags show` ServalTest first; `u` back |
| G07 a search that finds nothing (finding 7) | PASS | `no mag selected`, `no clips`; Esc restores |
| G08 end state | PASS | |

## Evidence

### G00 (`ev/g00.txt`, 23:12:03)

- **Backup:** `/home/magvault/backup-20261222-pred0e4037/`, holding magvault.sqlite (`.backup`, integrity ok, **schema 11**), magvault (9bb3276), magvault-helper, config, etc-magvault and the unit with its drop-in.
- **Start state:** 19 mags, 8 projects, 40 clips, 24 jobs.
  - `exports`: P-Close, P8a-Acl, P8a-Fix, P8a-One.
  - `bins` shows P5-close as the old clip-list card.
- **Modes from the last build's `rX`:**
  - **0650:** media files in P8a-One (PDTV-FX6_3985.MXF), P-Close and P8a-Acl (M2U00001.MPG).
  - **0654:** the cards of P-Close, P8a-Acl and P5-close.
  - **0640:** P8a-One's card (rewritten in the last run) and every file of P8a-Fix (copied after the grant).
  - **Files with any `x`:** P8a-One 15 of 17, P-Close 17/17, P8a-Acl 17/17, P8a-Fix 0/29, P5-close 2/2.
  - Their ACLs had `group:magvault-bins:r-x` and `mask::r-x`.
- **dmesg:** no SATA or amdgpu lines; 0 error lines.

### G01 (`ev/g01-build.txt`, `ev/g01.txt`)

- **Build:** 23:12:16–23:18:09 at d0e4037, rc 0.
- **Install:** at 23:18:20; serve pid 1680214.
- **sha256 `992fcf4d…`** is the same for the build, /usr/local/bin, `/proc/1680214/exe` and the client binary. All of them report `magvault 0.1.0 (d0e4037)`. The helper is unchanged.
- **Log at 23:18:21:**
  - `database upgraded: schema 11 → 12`, the only one in all logs;
  - `export worker started: 0 mag(s) waiting`.
- **`exports` and `bins`:** the same exports and states as in G00.

### G02 (`ev/g02-1.txt`, `ev/g02-3.txt`)

- **.1, 23:18:42, `magvault bins grant` as `magvault`:**

  ```
  /srv/magvault/bins: the group magvault-bins may read and delete exports (ACL)
  4 export(s) already in the bins granted too
  P5-close: not an export (no export card Magvault reads), left as it is
  rc=0
  ```

- **.2:**
  - **Files:** every file of the 4 exports is 640 (80 files), and no file there has an `x` bit.
  - **Media files and cards:** `group:magvault-bins:r--`, `mask::r--`. The inherited `user:magvaultclient:r-x` and `group::r-x` stay, but are `#effective:r--`.
  - **Folders:** the export folders and mag folders have `group:magvault-bins:rwx` and `default:group:magvault-bins:rwx`.
  - **P5-close:** its section of the record is byte-for-byte the same as in G00 (775 folder, 654 card, the last build's entries).
- **.3:** a second `grant` printed the same lines, and the whole ACL and mode record is identical to .2 (`diff` empty).

### G03 (`cap-g03-p5close-*`)

- **150x42:** `an old clip-list card (magvault-exportcard/1, before D35): not an export` on one line.
- **120x36:** `… before D35): not`, then `an export` on the next row.

### G04 (`ev/g04-*.txt`, `cap-g04-*`)

- **.1:** at 23:19:49 `Clip0002.MXF` (31623216 bytes, sha256 `3bdac53a…`) was deleted as `magvault`; rc 0. `e` FS5 Mag06 → `P8a-Fix`, Enter at 23:20:02.5.
  - **Log:**
    - 23:20:02 added again;
    - 23:20:06 `checking … in P8a-Fix`;
    - 23:20:11 `copying … into P8a-Fix`;
    - 23:20:15 `copied and checked (24 file(s), 231990507 bytes)`, complete;
    - event 61 export-done.
  - **Both TUIs, frames every 0.5 s, no key after Enter:** queued from 23:20:03, checking from 23:20:09, copying from 23:20:14, done from 23:20:19.
  - **The file:** back with the same sha256, `640`, source mtime 2015-01-01 00:03:43.
- **.2:** `e`, `P8a-Fix` again at 23:21:08, nothing changed.
  - **Log:** 23:21:11 `checking`; 23:21:16 `already there and checked`. There is no `copying` line since 23:21.
  - **Events:** no new file; the last is still 61.
  - **Both TUIs:** queued, then checking from 23:21:15, then done from 23:21:20. No frame showed `copying`.
- **.3:** `exportcard.txt.backup` (written 23:21:11) has `… | checking`. `exportcard.txt` (23:21:16) has `… | done`. Both are 640.

### G05 (`ev/g05*.txt`, `cap-g05-*`)

- Both TUIs were on A7III Mag10 (`exports none`). In the first: `e`, `P8a-Two`, Enter at 23:22:22.8. No key was pressed in the second.
- **Log:**
  - 23:22:22 export-create, export-add, event 62 export-started;
  - 23:22:26 copying;
  - 23:22:28 copied and checked (12 files, 97553017 bytes), complete;
  - event 63 export-done.
- **Second TUI:** `none` until 23:22:25.9; `P8a-Two queued` from 23:22:25.9, 3 s after the create; `P8a-Two done` from 23:22:31.2, 3 s after the copy ended.
- **Copying not seen:** the 2 s copying state was not seen in either TUI. That is shorter than the refresh, as the plan allows; the log is the evidence.

### G06 (`ev/g06-*.txt`, `cap-g06-*`)

- **`c` FS7 Mag07 into Unassigned, `y` at 23:23:36:**
  - **Details, at both sizes, the 120x36 TUI with no key:**

    ```
    projects  ServalTest (Mag07)
              Unassigned (Mag01)
    ```

  - **`mags show`:** `projects ServalTest (2026_11_27_ServalTest_FS7_Mag07), Unassigned (2026_11_27_Unassigned_FS7_Mag01)`.
- **`u` in Unassigned, `y` at 23:24:08:** "removed from Unassigned (in 1 other project(s))".
  - The second TUI, with no key, shows `project   ServalTest (Mag07)`.
  - `mags show` and the card list ServalTest only.

### G07 (`cap-g07-*`)

- **`zebra` Enter, at both sizes:** `0 mag(s) found`, `no match for every word`. Clips says `no clips`, and Details says `no mag selected`.
- **Esc:** the Mags pane comes back with FS7 Mag07 selected, its clips (A019C001…) and its Details, as before the search.

### G08 (`ev/g08.txt`, 23:25:31)

- **Build and database:** d0e4037, schema 12, integrity ok. 19 mags, 8 projects, 40 clips, 24 jobs, and 5 exports: P-Close, P8a-Acl, P8a-Fix, P8a-One, P8a-Two.
- **serve:** pid 1680214, NRestarts 0. The binary and /proc sha256 is `992fcf4d…`. Health ok. path.conf is unchanged.
- **zmag-02:** ONLINE, mounted, 3 copies, auto-backup off, no snapshots. Its drives are ZC20L911 and 314AKTRKFWCC, both ONLINE.
- **Data from this test:** P8a-Fix and P8a-Two stay. FS7 Mag07 is in ServalTest only, as Mag07.
- **Unchanged since G00:** sudoers.d, and the group magvault-bins (gid 1005).
- **Log:** 0 ERROR or WARN since 23:18:20.
- **dmesg:** 43 new lines (42 audit, 1 kauditd), with no SATA or amdgpu line.
- **Bins:**
  - All 97 files of the five exports are 640 with no `x` (`find -perm /111` gives 0).
  - P5-close keeps its 2 files at 654.
- **claude_vm:** the TUIs were quit (EXIT 0) and the tmux server killed.

## Screen review (§11)

- **Every capture was read.** The old findings 3, 4, 6 and 7 are fixed on screen:
  - the old-card line wraps whole;
  - an untouched TUI follows exports and project changes;
  - `checking` shows during a check;
  - a search with no result clears Clips and Details.
- **No problems found:** no text cut where it matters, no overlaps, no wrong colours (text captures only; no colour meaning in these steps), no keys shown that do nothing, no preselected destructive choice.

## Findings

1. **Files copied after a grant carry the group entry `rwx`, masked to `r--`.** Files a grant has passed over are `r--`. The re-copied files in P8a-Fix (G04.1) inherit `group:magvault-bins:rwx #effective:r--` from the folder's default entry. The effect is read-only either way, and the mode is 640.
   - *Risk:* a later `chmod g+w`, or any `setfacl -m` that recalculates the mask, would give the group write on those files only.
   - *Fix (optional):* after a copy, set the files' group entry to `r` (as grant does), or keep the default entry `rwx` but document that the mask is what keeps files read-only.

## sha256

| What | sha256 |
|---|---|
| magvault d0e4037 (build, /usr/local/bin, /proc/1680214/exe, client) | `992fcf4d8ef328063e9450ff72be7536b518efae83c3f6446b20a3630b4d4c7f` |
| magvault-helper (unchanged) | `156232619c0e128ebaa7a938aa09e1f4236b0401e42fe765d622925fcb292792` |
| old magvault 9bb3276 (backup) | `13815135f34e3c33bf175d5d559620545ac452eadc5cecdb6b24f7bfc220e484` |
| /home/magvault/config/path.conf (unchanged) | `c72b6eb69e30174586f6da0eb737f672932486b485ea6de014334da3fe4376ae` |

The backup's magvault.sqlite sha256 is in `ev/g00.txt`.

**Backup:** `/home/magvault/backup-20261222-pred0e4037/` on serval.

## What stays on serval

- **Export P8a-Two:** A7III Mag10, `bins/P8a-Two/`.
- **Export P8a-Fix,** copied again.
- **Grant's ACLs:** the read-only group entries on the four older exports.
- **Events** 61–63, and the database at **schema 12**.
- **From earlier runs:** the exports P8a-One, P-Close and P8a-Acl; the project P8a-Closed; the group magvault-bins; the forged request; and the old P5-close folder, as it was.

## Secret search

- **What was searched:** this report and every file in the assets folder.
- **Patterns:** `PRIVATE KEY`, `BEGIN OPENSSH`, `AAAAC3NzaC1lZDI1NTE5` (an ed25519 public key body), and `passw(or)?d *[:=] *<value>`.
- **Result:** no matches, except the pattern list in this section.
- **Not checked:** the test machine holds no copy of any real password, so a `grep -F -f <passwords>` was not possible. No password was typed in this run.
