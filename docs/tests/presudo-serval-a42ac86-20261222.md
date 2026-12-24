# Hardware test: the fixes retest's fixes on serval, before the sudo test, a42ac86, 22 December 2026

**Status: PASS with findings.** There is no blocking FAIL, and no step needed the `magvault` sudo password.

One check does not pass as written, and it is display only (non-blocking): G06 at 120x36. The status line keeps `custom job <id> for`, `queued: 1 clip(s)` and `(not a proxy)` whole, but its path reads `…ode/…/default-320p/`, not `custom_encode/…/default-320p/` (finding 1).

Finding 1 of the last run (the stale `projects.cache` after sync) is fixed: with two client TUIs refreshing, every write of the cache after the commit listed the new project. The report has 5 findings and 1 question.

- **Plan:** `docs/tests/plans/presudo-serval-20261222.md`.
- **Commit under test:** `a42ac86b5aedaf630d1ff2476ecc927de1b49c11` (`a42ac86`, head of `main`; it includes `68eee1c`). **Before:** `b965c55`.
- **Hosts:** serval is the server (`ssh serval`) and claude_vm the client (`~/mvclient-serval`). Only these two hosts were used.
- **Tester:** a Claude bot on claude_vm, which ran and checked every step itself. Times are UTC, 22 December 2026; the run went from 09:07 to 09:21.
- **Captures:** `docs/tests/assets/presudo-serval-a42ac86-20261222/`. Its `index.md` lists every capture, and its `ev/` folder holds the command output.
- **Backup:** `/home/magvault/backup-20261222-prea42ac86/` on serval. It holds:
  - the b965c55 `magvault` and the helper;
  - the config folder and `/etc/magvault`;
  - the unit and its drop-in;
  - `magvault.sqlite` (`sqlite3 .backup`, `integrity_check` ok, sha256 `765d2f4cd10a0177c6f0824ffb1212d6fb55d0406a176ccd34d2867affe20273`).

## Rules kept

- **Guidelines:** `/home/ubuntu/MAGVAULT_SERVAL_BRIEF.md`, `docs/testing-guidelines.md` §9–§11 and every "Out of bounds" rule of the plan (those of `phase5-close-fixes-serval-20261222.md`) were followed.
- **zpool and zfs:** no `zpool` command of any kind was typed, read-only ones included. No `zfs` command was typed by hand, so the §10 ZFS snapshot of the database was not taken; the `sqlite3 .backup` copy was.
- **Things not touched:**
  - wildraid, its drives, the old pool `zmag` and the OS disks;
  - the orphan mag folders and zmag-02's folders from before the wipe;
  - sdm, sdo, mpatha, mpathb and `/etc/multipath.conf`;
  - sshd, `authorized_keys` and WireGuard;
  - elever, dora and the production hosts.
- **zmag-02:** it was left imported, ONLINE and mounted, with auto-backup off. The Zmag manager's snapshots view (read-only, opened with `s`) showed "no snapshots" for zmag-02 in G03 and again in G08, so no snapshot was added.
- **Passwords:** no password was typed, written, put on a command line or put in a file, and no sudo popup or prompt came up in this run.
- **Sudoers:** `/etc/sudoers.d/` was listed at G00 and G08 and is the same: `README llm_runner llm_runner_reset llm_runner_setup magvault-test magvault-zmag serval-test-nopasswd zfs`.
- **Card image:** one card image, `Sony-NEX-VG20.img`, was attached read-only (`losetup -r`, `mount -o ro`; see `ev/mount.txt`). It was detached at the end.
- **Data:** nothing was deleted on serval. The empty folder `/home/magvault/config/""` from 21 December is still there.
- **Code and git:** no code was changed. Nothing was committed to `main`, and no pull request was opened.
- **Slip:** the G00 script was copied to serval as `/tmp/magvault-g00.sh` and run from there. It was left in place, because nothing is deleted on serval. Its text is in `ev/g00.sh.txt`. Later steps sent their scripts over `ssh serval bash -s` and left no file.
- **Method (G06):** to see the status line at both sizes from one job, the job was made in the 120x36 session. That session was then resized to 150x42 for one capture and back to 120x36. The last run instead made one job per size.

## Results

| Step | What | Result |
|---|---|---|
| G00 | Backup and start state | PASS |
| G01 | Build, install on both hosts, restart, sha256s, no `frame rate read again` | PASS (finding 3: a WARN at serve stop) |
| G02.1–3 | Sync with two client TUIs refreshing: `projects.cache` lists P-Sync at once and at every reading for a minute | PASS |
| G02.4 | `.projects.cache.lock`, `.requirements.cache.lock`, `.cameras.cache.lock`, empty | PASS (finding 5: an old `.tmp` file) |
| G03 | Zmag Contents pane in display-name order at both sizes | PASS |
| G04 | Encoder new-job list in display-name order; ↓ stops at the last | PASS (question 1) |
| G05 | Library `d` "mag folder" rows keep the margin; UUID on its own rows | PASS at 120x36; at 150x42 the UUID fits on one row, but the whole name takes two (finding 4, plan wording) |
| G06 | Encoder status line at 120x36 and 150x42 | **FAIL as written at 120x36 (non-blocking)**: `custom_encode/` is cut to `…ode/` (finding 1). PASS at 150x42. The job is done. Finding 2 covers the confirm popup. |
| G07 | `mags show` rate line has `fps` | PASS |
| G08 | End state | PASS |

## Evidence

### G00 Backup and start state (`ev/g00.txt`, 09:07:08)

- **Build and data:** `magvault 0.1.0 (b965c55)`, schema 10.
  - Counts: 17 mags, 5 projects, 36 clips, 20 encoder jobs, all done.
  - Clips by rate: `25/1` 2, `25/1i` 13, `50/1` 21.
- **Keys:** serihopper, magvault-client, rafiki, claude-vm.
- **zmag-02:**
  - `magvault zmags`: primary, here, mounted, ONLINE, 1.6 GB of 1.9 TB, 3 copies, auto-backup off.
  - `zmags status zmag-02`: ONLINE mirror, no known data errors, scan none yet. The drives are `ZC20L911 · 0x5000c500a280b904` and `314AKTRKFWCC · 0x5000039aabb80159`.
- **Service and config:**
  - The drop-in has `RuntimeDirectory=magvault`, `RuntimeDirectoryMode=0755` and `RestartPreventExitStatus=78`.
  - path.conf sha256 is `c72b6eb69e30174586f6da0eb737f672932486b485ea6de014334da3fe4376ae`.
- **dmesg:** no SATA, ata or amdgpu error lines (the buffer has wrapped). The last line is `[309950.283394]`.

### G01 Build and install (`ev/g01-build.txt`, `ev/g01.txt`)

- **Build:** on serval, `git checkout --detach a42ac86…` and `cargo build --release` as magvault, from 09:07:29 to 09:13:10, rc 0.
- **Install:** at 09:13:14 on serval, then serve was restarted (pid 1417549). `magvault 0.1.0 (a42ac86)` on both hosts, and `status --check` ok.
- **sha256 of `magvault`:** `7f1115b895ca48d0cb17c7f579a30536a30ab2ed52749f4bbc84cdd139d3854f`. It is the same for the build, `/usr/local/bin/magvault`, `/proc/1417549/exe` and the client's `~/mvclient-serval/bin/magvault`. The client was installed before it was used.
- **`magvault-helper`:** unchanged, `156232619c0e128ebaa7a938aa09e1f4236b0401e42fe765d622925fcb292792`.
- **Log at the restart:** no `frame rate read again` line. It has one WARN, written as the old serve stopped: `zmags not read: /usr/sbin/zfs failed (killed): no error output (the Zmag manager needs zfsutils-linux)` (finding 3). Then come `serve stopped`, `serve started (client commits)`, the encoder line and the events line.

### G02 Sync and the project list (`ev/g02.txt`, `ev/g02-watch/`)

**Set-up:**

1. Two client TUIs were left on the dashboard from 09:13:50 to after the last reading: one at 150x42 and one at 120x36. Their `.projects.cache.lock` and `.requirements.cache.lock` appeared at 09:13:49–50.
2. In a third TUI (150x42, with the VG20 image as scan root):
   - A new temp project P-Sync, 25 fps, location Lake-Natron.
   - The Server target was set to off; the pull line read "server later (mag stays pending)".
   - `p`, then "Already dumped…", answered "Pull again as a new mag" (Enter).
   - Mag f6d770d4 was ingested on the client at 09:15:28, server pending. The server log has only the client's forwarded WARNs.
   - That TUI was then quit.
3. A watcher (a 20 ms stat loop) saved a copy of `projects.cache` at every write, from 09:14:47 to 09:17:01.

**Sync:** `magvault sync` ran from 09:15:43 to 09:15:59.889, rc 0, "1 synced, 0 failed".

- The server log has `committed from client claude-vm … project P-Sync` at 09:15:57, and the client log has `committed on the server` at 09:15:59.
- The client log then has `magcard now names it 2011_05_01_P-Sync_VG20_Mag01`.

**Readings of `projects.cache`:**

| Reading | Time | Cache mtime | Lists P-Sync |
|---|---|---|---|
| before | 09:15:43.381 | 09:15:29.547 | no (0 lines) |
| at once | 09:15:59.906 | 09:15:59.582 | yes: `4f17af32-… \| P-Sync \| temp` |
| 10 s | 09:16:09.962 | 09:16:00.701 | yes |
| 20 s | 09:16:20.005 | 09:16:00.701 | yes |
| 30 s | 09:16:30.047 | 09:16:00.701 | yes |
| 40 s | 09:16:40.092 | 09:16:30.796 | yes |
| 50 s | 09:16:50.136 | 09:16:30.796 | yes |
| 60 s | 09:17:00.183 | 09:16:30.796 | yes |

**What the watcher saw:**

- 16 writes in all.
- The 7 writes up to 09:15:29.547 have no P-Sync.
- All 9 writes from 09:15:59.343 on list it, from sync and from the two TUIs' refreshes at 09:16:00, 09:16:30 and 09:17:00. No write after the commit put an older list back.

**Lock files (G02.4):** `.projects.cache.lock` (09:13:49), `.requirements.cache.lock` (09:13:50) and `.cameras.cache.lock` (09:15:43), all 0 bytes. The older `.dumps.txt.lock` and `.temp-projects.txt.lock` are also there, and so is a stale `.people.cache.141369.8d611e7b.tmp` from 21 December (finding 5).

### G03 Zmag manager contents

- zmag-02's Contents pane lists `P-Close_VG20_Mag01`, then `ServalTest_A7III_Mag04`, then `ServalTest_A7III_Mag13`, at both sizes. P-Close's day is 2011_05_01, which comes before 2026_11_27.
- The pane uses the 22-wide names without the day, so the day order is read from the mags themselves.
- The Server mags list (all projects) is in day order too.

### G04 Encoder new-job list

- At both sizes the list runs from `2011_05_01_ServalTest_VG20_Mag05` through 2015 FS5 Mag06 and the 2026_11_27 mags, ending at `2026_11_27_ServalTest_FX6_Mag03`.
- 16 presses of ↓ left the cursor on FX6 Mag03 at both sizes.
- Esc closed it with no job made.
- The list offers 12 mags of ServalTest only; question 1 covers this.

### G05 Library d

At 120x36, with AX53 Mag02 (Ngorongoro-Crater) selected, "mag folder" reads:

```
 20261127_Ngorongoro-Crater_AX53_
 video_
 aafd189e-9f8a-4706-ad25-
 b2164fce5c9a
```

Every row has the one-space margin. The UUID is on its own rows, broken after a hyphen.

At 150x42 it reads ` 20261127_Ngorongoro-Crater_AX53_video_` / ` aafd189e-9f8a-4706-ad25-b2164fce5c9a`. The UUID fits on one row. The whole folder name (74 characters) cannot fit one row of a pane about 46 columns wide (finding 4).

### G06 Encoder status line

- **The job:** custom job `a5aaf08a`, 1 clip (`PRIVATE/M4ROOT/CLIP/C0001.MP4`) of `2026_11_27_ServalTest_A7III_Mag10` (`20261127_Olduvai-Gorge_A7III_video_0633749d-…`), profile default-320p.
  - It was made from the 120x36 session at 09:19:19.
  - It started at 09:19:20 and was done at 09:19:30, on the CPU, in 10 s.
- **120x36** (120 columns used):

  `custom job a5aaf08a for …video_0633749d… queued: 1 clip(s), profile default-320p, to …ode/…/default-320p/ (not a proxy)`

  `custom job a5aaf08a for`, `queued: 1 clip(s)` and `(not a proxy)` are whole. The path is `…ode/…/default-320p/`, not `custom_encode/…/default-320p/` (finding 1).
- **150x42** (the same session, resized):

  `custom job a5aaf08a for …_Olduvai-Gorge_A7III_video_0633749d… queued: 1 clip(s), profile default-320p, to custom_encode/…/default-320p/ (not a proxy)`

  This passes.
- **Confirm popup at 120x36:** the destination is wrapped as `…_video_0633749d-d09d-4155-b3f4-80f23f86eaa5/default-32` / `0p/` (finding 2).

### G07 mags show (`ev/g07.txt`)

- `2026_11_27_ServalTest_CX350_Mag01`: `rate     25i/50 fps`.
- `2026_11_27_ServalTest_A7III_Mag10` (one rate): `rate     50 fps`.
- `2011_05_01_P-Sync_VG20_Mag01`: `rate     25i/50 fps`.

All rc 0.

### G08 End state (`ev/g08.txt`, 09:20:28)

- **Build and data:**
  - `magvault 0.1.0 (a42ac86)`, schema 10, `status --check` ok, `integrity_check` ok.
  - Counts: 18 mags (+1, P-Sync Mag01), 6 projects (+P-Sync (T)), 38 clips, 22 encoder jobs (+2: 320p `886c0b0f` for P-Sync and custom `a5aaf08a`, all done).
  - Clips by rate: `25/1` 2, `25/1i` 14, `50/1` 22.
  - copy_jobs: 3 done.
- **Keys:** as in G00.
- **zmag-02:** primary, here, mounted, ONLINE, 1.6 GB of 1.9 TB, 3 copies, auto-backup off. `zmags status zmag-02` is as in G00, and the snapshots view says "no snapshots".
- **Still there, as the plan says:** P-Sync, its mag and the G06 job.
- **Config and system:**
  - sudoers.d is as in G00.
  - The drop-in has `RestartPreventExitStatus=78`. serve is active, pid 1417549, NRestarts 0.
  - path.conf's sha256 is `c72b6eb6…`, as in G00, and the `""` folder is still there.
- **sha256s:** `/usr/local/bin/magvault` and `/proc/1417549/exe` are `7f1115b8…`; the helper is `15623261…`.
- **Health file:** `state: ok`.
- **dmesg:** 26 new lines after `[309950.283394]`, all `audit` (apparmor). There are no SATA, ata, ahci, amdgpu, error, reset or timeout lines.
- **On claude_vm:** the client TUIs were quit, the tmux server ended and the image detached. On serval, the `p5tui` tmux session (not this run's) was left alone.

## Screen review (§11)

- **Captures:** 13 screen states; `index.md` lists them.
- **Order:** every mag list seen is in display-name order: the Zmag Server mags and Contents, the Encoder new-job list, the Library mags and the Encoder queue. The old points about this are closed.
- **Display points open:**
  - The 120x36 status line's path (finding 1).
  - The 120x36 confirm popup's mid-word break (finding 2).
- **Colour:** no colour problems in the `.ans` status-line captures.

## Findings

1. **Encoder status line at 120x36 cuts `custom_encode/` to `…ode/`.**
   - **What:** the line is shortened to fit 120 columns. The folder is already reduced to `…video_0633749d…`, and the rest of the cut falls on the start of the path, so it reads `to …ode/…/default-320p/` instead of `custom_encode/…/default-320p/`, as the plan expects.
   - **Fix:** keep `custom_encode/` whole, like the verb.
     - Spend the shortening on the parts that repeat: `profile default-320p,` repeats the path's last folder and could go when the line is too long.
     - Or show only the folder's 8-character UUID (`0633749d…`).
2. **The confirm popup at 120x36 breaks the profile name mid-word.**
   - **What:** the destination wraps as `…80f23f86eaa5/default-32` / `0p/` (`cap-g06-confirm-120x36.txt`).
   - **Fix:** wrap the path after a `/`, `_` or `-`, as the Library's "mag folder" now does.
3. **WARN at serve stop: `zmags not read: /usr/sbin/zfs failed (killed): no error output (the Zmag manager needs zfsutils-linux)`.**
   - **What:** it was written at 09:13:14, as `systemctl restart` stopped serve while a zmag read's `zfs` child ran; the stop kills the child. The same kind of line (with `zpool`) is in the log for 2026-12-20 22:11:50.
   - **Why it matters:** zfsutils-linux is installed, so the hint points the admin the wrong way.
   - **Fix:** when serve is stopping, drop the read quietly, or log it at INFO as "zmag read stopped (serve stopping)". Keep the zfsutils hint for a missing binary (ENOENT) only.
4. **Plan wording, G05 at 150x42:** "it fits on one row" cannot hold for the whole folder name. It is 74 characters, and the Player pane is about 46 columns wide at 150x42. The UUID does fit on one row, as seen.
   - **Fix:** say "the UUID fits on one row" in the plan (and in `docs/screen-tour.md` if it says the same).
5. **A stale temp file in the client's config folder.**
   - **What:** `.people.cache.141369.8d611e7b.tmp` (248 bytes, 2026-12-21 20:53 UTC) is still there. It was left by a write from before this build that never got renamed. The client does not clean such files up.
   - **Also:** `people.cache` and `locations.cache` take no `.lock` file in this run. They are only written by sync, so this may be by design.
   - **Fix:** on start, remove `.<name>.<pid>.<rand>.tmp` files in the config folder whose pid is not running. If the TUIs ever write the people and locations caches, give them the same fetch-and-write turn-taking as `projects.cache`.

**Question 1 (G04):** the Encoder's new-job list offers ServalTest's 12 mags only. It leaves out the 5 mags in temp projects (P-Close, P-Fix ×2, P-LetGo, P-Sync) and FX6 Mag08 (0 clips). Leaving out the temp projects' mags looks deliberate (they are waiting for a producer). If so, a line under the list ("mags in temp projects are not offered") would say so.

## Secret search

Before committing, the report, every capture, every `ev/` file and the G00 script were searched for:

- `PRIVATE KEY`;
- `BEGIN OPENSSH`;
- `AAAAC3NzaC1lZDI1NTE5`;
- `password` or `passwd` followed by `:` or `=` and a value.

**Nothing was found.** A `grep -F -f` against the real passwords was not possible: the tester holds none, and none was used. The fingerprints in `ev/g00.txt` and `ev/g08.txt` are `SHA256:` fingerprints, not keys.
