# Retest of the Phase 7 fixes at `ec03615` on **serval**, 2026-12-21

- **Status:** **PASS with findings. No blocking FAIL.** Two non-blocking FAILs: R06.4 (finding 1) and R08.2 (finding 2). No step SKIPPED. No step needed the `magvault` account's sudo password, so none is deferred as **sudo: Wednesday**. Some parts could not be reached; they are listed under each step: R02.3, the three-copy case of R08.6, and R11 in Logging.
- **Machines:** server serval; client claude_vm.
- **Date:** 2026-12-20, 22:05–22:31 UTC. That is 2026-12-21, 00:05–00:31 SAST (UTC+2), the date the file name uses. All times below are UTC.
- **Tester:** Claude on claude_vm. Every step was run and checked directly; there was no LLM runner.
- **Commit:** `ec03615` (head of `main` at the start, and still at the end). Before: `80f08bb`, schema 9.
- **Plan:** `docs/tests/plans/phase7-fixes-serval-20261221.md` (R00–R13).
- **Captures:** `docs/tests/assets/phase7-fixes-serval-ec03615-20261221/` (see its `index.md`). **Card layouts:** its `layouts/` folder.
- **Backup:** `/home/magvault/backup-20261221-preec03615/` on serval, plus the snapshot `wildraid/magvault/db@pre-ec03615` (22:05).

## Rules kept, and the slips

- Not touched: wildraid's drives (apart from R00's database snapshot and normal magvault data), the old pool zmag, the OS disks, orphan mag folders, sshd, `~magvaultclient/.ssh/authorized_keys`, WireGuard, `/etc/multipath.conf` (mpatha not flushed), sdm, sdo, Z1Z91EMK (mpathb), elever, dora and the production hosts.
- No `zpool import`/`export`, `zfs destroy`, `rollback` or `receive -F` was typed. The only `zfs` command typed was R00's snapshot. `zpool list`/`zfs list` were used to read state.
- zmag-02's drives were checked by WWN at R01 and R13: `0x5000c500a280b904` (ZC20L911) and `0x5000039aabb80159` (314AKTRKFWCC). Both were ONLINE and mounted, as at the start.
- `/etc/sudoers.d/` was recorded at R01 and R13 and not changed (see finding 13).
- No code, `path.conf` root or `magvault.conf` was changed. `encoder: gpu` stayed as it was.
- No password or secret was typed, stored or captured. No magvault sudo popup appeared during the run.
- **Card images:** all eight were attached `losetup -r -P` and mounted `-o ro` on claude_vm. A copy of `Sony-PXW-FS7.img` was attached the same way in `/tmp` on serval. All were unmounted and detached, and the serval copy was deleted (22:20). The sha256s of the originals are below. Their sizes and times (2026-11-27) are unchanged.
- The TUI ran in tmux at 150x42 and 120x36. Each capture was reviewed (§11); see "Screen review".
- **Slip 1.** In the Encoder I pressed `r` three times meaning refresh. There it means *retry*, the same slip as last run. The TUI refused each press locally (`… is running: retry is for a failed …`, capture `r05-encoder-A-running`), or the press only closed that popup. serve's log has no `job-retry` after 18:48, so nothing was sent.
- **Slip 2.** R04.3 was first run over plain ssh with `n` piped in. Ingest refused, as it should: `confirmation needed but stdin is not a terminal`, rc 1, and nothing was copied. It was then run in tmux and answered `y` there.
- **Slip 3.** My first `z` in the Project manager went to P7-Temp, not ServalTest, because Home does not move the selection. The popup said `P7-Temp (T) has no mags.` and nothing was sent.

## Result

| Step | Result |
|---|---|
| R00 Backup | **PASS** |
| R01 Start state | **Done** |
| R02 Build, install, short names | **PASS** 1, 2, 4. 3 only partly testable: every profile was shipped and none had a short name |
| R03 The server's names on every card | **PASS** |
| R04 Real cards | **PASS** 1–3. 4: one image not detected (findings 6, 7) |
| R05 Encoder | **PASS** |
| R06 A mag by its name | **PASS** 1–3. **FAIL (non-blocking)** 4 (finding 1) |
| R07 `bins show` | **PASS** |
| R08 Project manager | **PASS** 1, 3, 4, 5, 6. **FAIL (non-blocking)** 2 (finding 2). Three-copy case of 6 not reachable (two were missing) |
| R09 Zmag manager | **PASS** |
| R10 Dashboard | **PASS** |
| R11 Wrapped text keeps its indent | **PASS** in the Encoder. In Logging the question fits one row at 120x36, so nothing wraps |
| R12 Screen tour | **Done** for the listed screens |
| R13 End state | **Done** |
| sudo: Wednesday | none |

### The findings of the run at 80f08bb

| Finding | Now |
|---|---|
| 1 short names | fixed (R02, R03, R04.2) |
| 2 `bins show` | fixed (R07) |
| 3, 4 Encoder `MagNN`, status | fixed (R05.1) |
| 5, 6 frame rates, columns | fixed (R08.1) |
| 7 names in `encoder new`/`clips`/`reconcile` | fixed (R06.1–3). One help example still missing (finding 1) |
| 8 cut names | fixed (R09.1) |
| 9 snapshots by name | fixed (R09.2) |
| 10, 12 Dashboard keys line and help | fixed (R10) |
| 11 Project manager keys at 120x36 | fixed (R08.4) |
| 13 `z` status line | the wording is fixed for three or more copies (not reachable here). With two copies the line is still cut (finding 3) |
| 14 Zmag help | fixed (R09.3) |
| 15 Esc on a form | fixed (R08.5) |
| 16 same-second jobs | fixed (R05.2) |
| 17 small things | merged temp, wrapped indent and ingest summary fixed. The mag count is first but missing at 0 (finding 2). serve's log still names the CPU profile (finding 8) |

## Evidence

### R00 Backup
- `/home/magvault/backup-20261221-preec03615/` holds `magvault` and `magvault-helper`, `config/`, `etc-magvault/`, the serve unit with its override, and `magvault.sqlite` made with sqlite3 `.backup`. Its integrity check is `ok`, schema 9, sha256 `3739e4e4134fa0b5ad997852ea7ea0362694c7b08584ebf8550b6babccdbb12a`.
- Snapshot `wildraid/magvault/db@pre-ec03615`, 22:05.

### R01 Start state (22:05)
- Build `80f08bb`, schema 9. The database held 9 mags, 23 clips, 5 projects and 14 encoder jobs.
- The queue was running and `encoder: gpu` was set. zmag-02 was mounted and ONLINE with 8 copies; zmag-01 was forgotten. root_golden was at 12.19%, `/` at 46%.
- All 10 camera profiles had no `short_name`. They were owned `magvault:magvault-producer` and dated 12 Dec.
- The names used profile ids, e.g. `2011_05_01_ServalTest_sony-vg20_Mag06`.
- The card of mag `042abf48` already said `…_VG20_Mag06`; `113b8bfe`'s said `…_sony-ilce-7m3_Mag07`. On the client, both staged cards had the short names.
- `/etc/sudoers.d/` held `README`, `llm_runner`, `llm_runner_reset`, `llm_runner_setup`, `magvault-test`, `magvault-zmag`, `serval-test-nopasswd` and `zfs`. `magvault-test` reads `magvault ALL=(root) NOPASSWD: ALL` and is dated 2026-12-20 19:19:42.

### R02 Build, install, short names
- Built on serval from 22:05:58 to 22:11:28, rc 0, no warnings.
- Installed at 22:11:50. `magvault 0.1.0 (ec03615)`; `status --check` gave `ok`.
- `magvault` sha256 `36e34f85…93a6e3`: the same in `/usr/local/bin`, in the running serve's `/proc/<pid>/exe` and in the client's copy. The helper is unchanged.
- **R02.1–2:** at start serve logged ten INFO `profiles` lines, e.g. `camera profile sony-vg20 saved (short_name) by serve (shipped short name)`.
- Each file differs from its backup by one added line: `short_name:` AVCHD, CX350, A7SIII, AX33, AX53, A7III, FX6, FS5, FS7 and VG20.
- The rewrite also changed each file's group to `magvault` and its time (finding 4). At the restart serve logged a misleading WARN (finding 5).
- **R02.3:** only partly testable. No installed profile had a short name of its own, and none was unshipped.
- **R02.4:** a second restart at 22:12:21 logged no `profiles` line, and the files were byte-identical with the same times.

### R03 The server's names on every card
- **R03.1:** `reconcile --all` at 22:12:37 rewrote 8 cards (`database wins: projects`); `042abf48`'s was already right. Each got `.magvault/magcard.20261220-221237.backup`, which differs from the new card only in the name line. A second run reported every mag `ok`.
- **R03.2:** the cards now say `2011_05_01_ServalTest_VG20_Mag06` and `2026_12_20_ServalTest_A7III_Mag07`. The Library and Logging show the same (captures `r03-library`, `r03-logging`).
- **R03.3:** client `magvault sync` at 22:13. `cameras.cache` starts `format: magvault-cameras/2`, and each line ends with the short name.
- **R03.4:** both staged cards have the same `# projects` line as serval's.

### R04 Real cards
**R04.1 Layouts.** Each listing and Magvault's detection is in `layouts/`. `magvault cards --details --scan-root` gave rc 0 and listed 7 of the 8.

| Image | FS | Top folders | Magvault detects |
|---|---|---|---|
| Panasonic-AG-CX350 | exfat | `CONTENTS/` (P2), `PRIVATE/AVCHD`, `PRIVATE/PANA_GRP`, `DCIM` | P2 + PANA_GRP + AVCHD, 4 clips, 176.6 MB |
| Sony-FDR-AX3 | exfat | `PRIVATE/M4ROOT`, `PRIVATE/AVCHD`, `AVF_INFO` | XAVC + AVCHD, 3 clips; the camera is guessed as **FDR-AX53** from the sidecar XML (finding 7) |
| Sony-FX6-ACAE-E116 | exfat | `XDROOT/` (Clip, Sub, Take, General/LUT), `SONY` | XDCAM XDROOT, 2 clips, 726.3 MB |
| Sony-FX6-PMHOME | vfat | `PMBP/LICENSE` only | **not listed**: no media (finding 6) |
| Sony-ILCE-7M3 | exfat | `PRIVATE/M4ROOT`, `PRIVATE/AVCHD`, `AVF_INFO` | XAVC, 1 clip |
| Sony-NEX-VG20 | exfat | `MP_ROOT/100PNV01`, `PRIVATE/AVCHD`, `AVF_INFO` | MP_ROOT + AVCHD, 2 clips; "files match an ingested mag 042abf48" |
| Sony-PXW-FS5 | exfat | `PRIVATE/M4ROOT`, `PRIVATE/XDROOT`, `PRIVATE/AVCHD` | XDROOT + AVCHD, 4 clips |
| Sony-PXW-FS7 | exfat | `XDROOT/` (Clip, Sub, Take, General) | XDROOT, 3 clips, 519.3 MB |

**R04.2 Client ingest** of `Sony-FX6-PMHOME`, `--camera sony-ilme-fx6 --no-sync --yes`, at 22:13:43.
- Accepted as mag `20240717_0bea142a`: 0 clips and 33 other files. The shoot day 2024-07-17 was guessed from file times. The summary said `card meets the project requirements` and `not checked: frame rate` (finding 6).
- The staged card ended `2024_07_17_ServalTest_FX6_MagNew`.
- `magvault sync` at 22:13:55: serval committed it as number 8. Both cards now end `2024_07_17_ServalTest_FX6_Mag08`, and the client log says `magcard now names it 2024_07_17_ServalTest_FX6_Mag08`. **PASS** for the naming the step tests. That mag has no clips and no job.

**R04.3 Server ingest summary.** The image copy's sha256 matched the original. It was mounted read-only on serval's `/dev/loop5` and ingested at 22:17 in tmux:
```
  proxy       320p job queued: default-320p-gpu (GPU), else default-320p
```
Answered `y`: `ingested 20261127_18915ef1-…` with 12 files, 3 clips, 519.3 MB and `proxy 320p job queued`. That is one job, `a8186cc0`, done 3/3 at 22:19:20. Two of its clips decoded on the CPU, a fallback serve logs. Its card says `2026_11_27_ServalTest_FS7_Mag09`. The copy was unmounted, detached and deleted.

**R04.4:** see findings 6 and 7.

### R05 Encoder
- **R05.1:** queue paused at 22:22:44. At both sizes every job line ends with its status (`· done 22:19`, `· cancelled 19:00`, `· prio +0 · 1 clip(s)`). The selected job's `Mag` line reads `ServalTest_FS7_Mag09`.
- **R05.2:** one shell line, `encoder new 2026_11_27_ServalTest_A7III_Mag01 --profile hevc-hq; encoder new 2026_12_20_ServalTest_A7III_Mag07 --profile hevc-hq`, gave `ebc558a4` (A) and `c0c58962` (B). Both have `created_at` 2026-12-20T22:22:57Z, the first try.
- The list shows A above B. On resume (22:23:17) A started and B waited. Both were cancelled at 22:23:28; the queue is running as in R01.

### R06 A mag by its name
- **R06.1:** `encoder clips 2026_12_20_ServalTest_A7III_Mag07` lists `PRIVATE/M4ROOT/CLIP/C0001.MP4` and `C0002.MP4`.
- **R06.2:** `encoder new … --profile hevc-hq --file PRIVATE/M4ROOT/CLIP/C0001.MP4` was queued as `03c35d0f` and cancelled.
- **R06.3:** `reconcile 2026_12_20_ServalTest_A7III_Mag07` gave `ok 20261220_113b8bfe-…`.
- **R06.4:** `encoder`, `zmags`, `logging`, `mags` and `exports --help` each give `2026_12_03_Bamba_FX6_Mag04` in their example. `reconcile --help`'s only example is `reconcile --all --verify-hashes`. Three help texts still say "A mag is named by its folder or UUID", although `mags show` and `logging show` take the display name. **FAIL (non-blocking)**, finding 1.

### R07 `bins show`
`bins show P5-cuts` lists `2015_01_01_ServalTest_FS5_Mag03  Clip0003.MXF` and `2026_11_27_ServalTest_FX6_Mag02  PDTV-FX6_3985.MXF` / `3986.MXF`. That is the grouping the Export bins screen shows (`r12-bins-p5cuts`). `CliCuts_20261220` is the same.

### R08 Project manager
- **R08.1:** ServalTest's frame rates read `50 fps`, `25/50 fps`, `25i/50 fps`, `25 fps` and `25i/25/50 …`. None is a fraction. A cut column keeps a space before the next.
- **R08.2:** `ServalTest  · 9 mag(s)  · requires 25 fps`, and the count is whole at 120x36. But a project with no mags has no count: `P7-Temp (T)  · requires 25 fps`, and Unassigned. **FAIL (non-blocking)**, finding 2.
- **R08.3:** P7-Temp shows `Merged 2026-12-20T18:50:41Z into ServalTest by magvault` and the list `Merged into ServalTest`. `projects show P7-Temp` gives `merged 2026-12-20T18:50:41Z into ServalTest by magvault`.
- **R08.4:** at 120x36 the keys line ends `· z zmag · r · Esc · F1`. At 150x42 it is the full line with `z to a zmag`.
- **R08.5:** `n`, `R08Discard`, Esc brings `Discard changes?`. `x` goes back with the name kept, and the `x` is not typed. Esc then `y` closes the form. `n` then Esc closes it at once. serve has no project `R08Discard`.
- **R08.6:** `z` on ServalTest showed zmag-02 with `7 of 9 here`, then `Copy 2 mag(s) of ServalTest to zmag-02 (520.1 MB)?`. After `y` (22:26:06) the status line gives serve's answer for each copy, but the second is cut (finding 3). Both copies were `complete` by 22:26:27. The three-copy wording could not be shown: only two mags were missing.

### R09 Zmag manager
- **R09.1:** with all projects, the cut names start with the project: `ServalTest…Mag01`, `P7-TempS_A…Mag01`, `CliTest_20…Mag01`.
- **R09.2:** in snapshots the "selected mag" reads `CliTest_20…Mag01`. After `m` the title is `Snapshots · CliTest_20261220_A…Mag01`. Nothing was held or destroyed. zmag-02 has no snapshots.
- **R09.3:** F1 says `n new zmag (2 to 12 raw drives)`. The empty-contents text appears only when no zmag is known, which cannot be reached here without changing pools. At `ec03615` its source (`src/tui/server/zmag/view.rs:226`) reads `… or n makes one from 2 to 12 raw drives.`

### R10 Dashboard
- **R10.1:** as `magvault`, at both sizes, the keys line is `↑↓ Enter open · a module's letter opens it · r refresh · d details · F1 help · q quit`. As `magvault-producer` it is `m Project manager · g Logging · l Library · e Export bins · v Logs · r refresh · d details · F1 help · q quit`.
- **R10.2:** F1 opens `Help · Dashboard`, listing m, g, l, e, v, t, s, k, z and p each with its module.

### R11 Wrapped text keeps its indent
- Encoder, new job, question at 120x36: `New job: 2 clip(s) of 2026_12_20_CliTest_20261220_A7SIII_Mag01, profile hevc-hq (libx265 ·` wraps to `source size · 40Mb/s · mp4).` under the start of `New job:`. Cancelled with `n`; no job was added (18 jobs, none queued).
- Logging, "mark complete" for the longest name: the popup is wide enough at 120x36 that each line fits on one row, so nothing wraps. Cancelled with `n`.

### R12 Screen tour
Captured at both sizes:
- Dashboard: idle, `↓` moved, F1 help, producer.
- Encoder: running, paused, one running and one waiting, each step of the new job popup.
- Project manager: list, new form, discard popup, merge popup, help; `z` popup and confirm.
- Zmag manager: main, snapshots for a zmag and for a mag, help.
- Export bins: list, and one export.

The states the tour lists that cannot be reached without changing data or pools are not captured: failed jobs, an edit refused, nine zmags, a forgotten zmag's actions, an empty bins folder.

### R13 End state (22:30)
- Build `ec03615`, schema 9, integrity `ok`. The database holds 11 mags, 26 clips, 5 projects and 18 jobs, none queued or running.
- The queue is running and the encoder is GPU, as in R01.
- zmag-02 is ONLINE and mounted, with 10 copies. zmag-01 is forgotten. root_golden is at 14.98%; `/` at 46%.
- **New mags:**
  - `20240717_0bea142a` (`2024_07_17_ServalTest_FX6_Mag08`, 0 clips, from the client);
  - `20261127_18915ef1` (`2026_11_27_ServalTest_FS7_Mag09`, 3 clips, from serval).
  - Both are now also on zmag-02.
- **New jobs:** `a8186cc0` (done) and `ebc558a4`, `c0c58962`, `03c35d0f` (cancelled).
- **Profiles changed in R02:** all ten `.cam` files, each with one `short_name:` line. They are now `magvault:magvault`, dated 22:11:50.
- `/etc/sudoers.d/` is as in R01. On serval no loop device is left but snapd's, and nothing is left in `/tmp`. On claude_vm no loop device is left.
- A `magvault ui` started on 18 December (pts/0) still runs as `magvault` on the old binary. It was not started by this run and was left alone.
- The tmux sessions were closed.

## Screen review

| Capture | What is wrong | Finding |
|---|---|---|
| r08-projects-* | `P7-Temp (T)` and Unassigned have no mag count | 2 |
| r08-projects-* (120x36) | CliTest's line ends in a bare `·` where `HD` is cut | 2 |
| r08-z-status | the status line cuts the second copy's answer | 3 |
| r08-projects-servaltest | "Project log (latest)" starts with the oldest entry; wrapped log lines start at the pane's left edge | 9 |
| r03-logging | FX6_Mag08 (0 clips) is not in the list | 6 |
| r12-projects-help | `a` is listed for approve and for About | 10 |
| r05-encoder-A-running | the retry refusal (slip 1, not a defect) | — |

The other captures show no defect. The names in the Library and Zmag manager lists are cut to `ServalTest…MagNN`, so the camera is lost at both sizes. Within a project `MagNN` is unique, so that is not counted as a defect.

## Findings

None is a risk to data.

1. **Help still says a mag is named by folder or UUID, and `reconcile --help` has no example by name** (R06.4).
   - `src/cli/help.rs:494`, `:569` and `:595` say "A mag is named by its folder or UUID", but the commands take display names.
   - *Fix:* say "by its display name, folder or UUID", as `reconcile --help` does. Add `magvault reconcile 2026_12_03_Bamba_FX6_Mag04` to its examples.
2. **The project list drops the count at 0 mags, and cuts in the middle of a requirement** (R08.2).
   - `src/tui/server/project_manager/view.rs:38` prints `· n mag(s)` only when `p.mags > 0`.
   - At 120x36 CliTest's line ends `requires 25 fps ·`.
   - *Fix:* always print the count (`· 0 mag(s)`), or change the plan if hiding it is meant. Cut whole requirement items, not mid-item.
3. **After `z` with two copies, the status line is cut** (R08.6, finding 13 of the last run).
   - `src/tui/server/app.rs:441` joins up to two answers with ` · `. Two copy answers are about 200 characters, so the second is lost at 150 columns.
   - *Fix:* use the short form (`2 accepted by serve; the last: …`) from two answers, or a shorter answer per copy.
4. **serve's start-up short-name save changes the profile files' group and time** (R02).
   - The files went from `magvault:magvault-producer` to `magvault:magvault`, and every time is now 22:11:50. `save` (`src/profile_edit.rs:366`) uses `atomic_write`, which makes a new file.
   - A producer-group setup may lose access, and the time no longer says when a person last edited the profile.
   - *Fix:* give the temp file the original's group and mode before the rename.
5. **A misleading WARN when serve restarts:** `zmags not read: /usr/sbin/zpool failed (killed): no error output (the Zmag manager needs zfsutils-linux)` at 22:11:50.
   - zfsutils-linux is installed; the `zpool` child was killed by serve's own stop.
   - *Fix:* in `src/zmag/copy.rs:98`, do not warn when the child was killed during shutdown. Otherwise, name the signal rather than suggest a missing package.
6. **A card with no clips is ingested, and passes the requirement check** (R04.2; for step 7).
   - `Sony-FX6-PMHOME` holds only `PMBP/LICENSE` files. `magvault cards` does not list it, but `ingest` accepts it.
   - The summary guesses XAVC, S-Log3 and S-Gamut3.Cine, and a shoot day from file times. It says `card meets the project requirements` (`src/ingest/check.rs:166`) beside `not checked: frame rate`.
   - Mag 8 now has 0 clips and is missing from Logging.
   - *Fix:* stop before the copy when no clip is found (`no clips on this card`), or ask with that said. Do not say "meets" when nothing was checked.
7. **The `Sony-FDR-AX3` image is detected as an FDR-AX53** from its clip sidecar XML (R04.1).
   - The camera may be an AX53 and the file name wrong, or the profile match is off.
   - *Fix:* check the sidecar's model field against the camera before step 7 uses this image for the AX3 profile.
8. **serve's log names the CPU profile for a GPU proxy job.**
   - `320p proxy job queued for 20261127_18915ef1-… (3 clips, profile default-320p)`, while the summary and the job say `default-320p-gpu`.
   - `src/ingest/mod.rs:379` logs `plan.proxy_profile`; commit `9658082` fixed only the summary.
   - *Fix:* log the profile the summary names.
9. **The Project manager's "Project log (latest)" shows the oldest entries first, and its wrapped lines lose their indent.**
   - ServalTest's log starts at 2026-12-13 00:53. Today's entries are off the screen.
   - *Fix:* list newest first, or show the tail. Use the popups' wrap-with-indent helper for the log lines (`src/tui/server/project_manager/view.rs:93`).
10. **Small things.**
    - In the Project manager's help, `a` is both "approve a temp" and "About Magvault" (inside the help).
    - `magvault cards` prints `dump: not dumped [red]` (`src/cli/cards.rs:46`): a colour name in plain text.
    - In the Encoder, `r` is retry while most screens use `r` for refresh. The same slip happened twice in two runs.
11. **Known gaps, not FAILs:**
    - serve's answers and log lines name mags by folder (R05.2, R06, R08.6).
    - New mag folders are still `YYYYMMDD_<uuid>`.
12. **For step 7, from the layouts:** the CX350 card carries P2 (`CONTENTS/`), AVCHD and `PANA_GRP` together. FS5 carries XDROOT under `PRIVATE/` beside M4ROOT and AVCHD. The FX6 E116 card has `XDROOT/General/LUT`. Every shoot day was guessed from file times, which on these images are copy times (2026-11-27), not shoot times.
13. **Wednesday's sudo test will stop as things stand.**
    - `/etc/sudoers.d/magvault-test` (`magvault ALL=(root) NOPASSWD: ALL`, created 2026-12-20 19:19:42, not by this run) is still there at R13.
    - Under testing-guidelines §9 a rule that lets `magvault` skip the password stops that test.
    - *Fix:* the owner removes it before Wednesday. This run did not touch it.

## sha256

| File | sha256 |
|---|---|
| `magvault` at `ec03615` (installed, running serve, client) | `36e34f853073de13568dda21c9a74b7440d1fd3096cf31ff083948908893a6e3` |
| `magvault` before (`80f08bb`, in the backup) | `5e5848b4c5bb8ff50c0585ef859a541b187b95950de00fa63bec8f228cbb7701` |
| `magvault-helper` (unchanged) | `59448da8e279ccef7813605dc3610b0c865ee4513a9fe748bcce29411f8ae967` |
| `magvault.sqlite` backup (R00) | `3739e4e4134fa0b5ad997852ea7ea0362694c7b08584ebf8550b6babccdbb12a` |
| `Panasonic-AG-CX350.img` | `ba3e1cde2b5fc3bb1bf9da3a4bd9ec61bffd787859e1ad3af245e5e5607a9ebf` |
| `Sony-FDR-AX3.img` | `04d6bef8b38766c26ba2cf79565d1d6fa8cc05cf45a72992ba6aa82ca12ab587` |
| `Sony-FX6-ACAE-E116.img` | `115fdc6a69ac0ccde7d00ce498fe5453535010c488930967a4360169af29446e` |
| `Sony-FX6-PMHOME.img` | `7e518b2aaa587cb3f640f92dd980bc89b9d0061a900bada312a17e8c2200b170` |
| `Sony-ILCE-7M3.img` | `a1ce91560fa5981c214f0e3cd903d077bc980bf1c11f8b8c9aadc4199d7cd9da` |
| `Sony-NEX-VG20.img` | `3dbac7e368c37bf609e1377c78b53b86f6f85fbb649c8127ff453b00a227a1d3` |
| `Sony-PXW-FS5.img` | `6e81f60d5e184ef549da56136f1dfff7df3e121941539fb0844ec88d84fa764f` |
| `Sony-PXW-FS7.img` (and its serval copy) | `f4e8e70c9a08cc9b44a2981828c63d6dfcc8561f8bd5f6b40a54050190fe1d23` |

## Secret search

Before the commit, the report, `index.md`, every capture and every layout file were searched for `password`, `passwd`, `secret`, `token`, `PRIVATE KEY`, `ssh-ed25519`, `ssh-rsa`, `BEGIN `, `api_key` and long base64 runs.

- The only hits are text Magvault itself shows: the Zmag help's "ask for the sudo password every time", and this report's own words about passwords.
- The `PRIVATE` hits are the cameras' `PRIVATE/` folder.
- No password, key or token is in any file.
