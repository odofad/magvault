# Hardware test: the fixes retest's fixes on serval, before the sudo test, 1d2da64, 22 December 2026

**Status: PASS.** Every step passes; there is no FAIL, blocking or not. No step needed the `magvault` sudo password.

This is the second run of this plan on 22 December. The first ran at `a42ac86` (branch `claude/presudo-serval-a42ac86-20261222`). Since then `main` gained `0c70852`…`d32c893`, the fixes of that run's findings 1–3 and 5 and its question 1, plus the new plan `presudo2-serval-20261222.md`. This run follows the plan that was asked for, `presudo-serval-20261222.md`. Its checks also show the new fixes at work:

- **Status line at 120x36:** keeps `custom_encode/…/default-320p/`.
- **Confirm popup:** wraps after a hyphen.
- **Left-over temp file:** removed at the client's start.
- **New-job list:** says which mags it offers.

No new findings. Two notes remain (below).

- **Plan:** `docs/tests/plans/presudo-serval-20261222.md`.
- **Commit under test:** `1d2da643fd4d1d8d198428028db9f2fb4ef16e18` (`1d2da64`, head of `main`; it includes `68eee1c`). **Before:** `a42ac86`, which this plan's first run installed. The plan's own "before" is `b965c55`.
- **Hosts:** serval is the server (`ssh serval`) and claude_vm the client (`~/mvclient-serval`). Only these two hosts were used.
- **Tester:** a Claude bot on claude_vm, which ran and checked every step itself. Times are UTC, 22 December 2026; the run went from 11:19 to 11:31.
- **Captures:** `docs/tests/assets/presudo-serval-1d2da64-20261222/`. Its `index.md` lists every capture, and its `ev/` folder holds the command output.
- **Backup:** `/home/magvault/backup-20261222-pre1d2da64/` on serval. It holds:
  - the a42ac86 `magvault` (`7f1115b8…`) and the helper;
  - the config folder and `/etc/magvault`;
  - the unit and its drop-in;
  - `magvault.sqlite` (`sqlite3 .backup`, `integrity_check` ok, sha256 `f92c83867b4ea5bae1257bc3c2f38dc7dfca02573a83144f1cedf94d67072b91`).

## Rules kept

- **Guidelines:** `/home/ubuntu/MAGVAULT_SERVAL_BRIEF.md`, `docs/testing-guidelines.md` §9–§11 and every "Out of bounds" rule of the plan were followed.
- **zpool and zfs:** no `zpool` command of any kind was typed, read-only ones included. No `zfs` command was typed by hand, so the §10 ZFS snapshot of the database was not taken; the `sqlite3 .backup` copy was.
- **Things not touched:**
  - wildraid, its drives, the old pool `zmag` and the OS disks;
  - the orphan mag folders and zmag-02's folders from before the wipe;
  - sdm, sdo, mpatha, mpathb and `/etc/multipath.conf`;
  - sshd, `authorized_keys` and WireGuard;
  - elever, dora and the production hosts.
- **zmag-02:** it was left imported, ONLINE and mounted, with auto-backup off. The Zmag manager's snapshots view (read-only, `s`) showed "no snapshots" for zmag-02 at G03 and at G08: no snapshot was added.
- **Passwords:** no password was typed, written, put on a command line or put in a file, and no sudo popup or prompt came up.
- **Sudoers:** `/etc/sudoers.d/` was listed at G00 and G08 and is the same as in the first run: `README llm_runner llm_runner_reset llm_runner_setup magvault-test magvault-zmag serval-test-nopasswd zfs`.
- **Card image:** `Sony-NEX-VG20.img` was attached read-only (`losetup -r`, `mount -o ro`; see `ev/mount.txt`) and detached at the end.
- **Data:** nothing was deleted on serval. The empty folder `/home/magvault/config/""` is still there. Two scratch scripts from earlier runs are still in serval's `/tmp`: `/tmp/magvault-f03-1.sh` and `/tmp/magvault-g00.sh`. This run sent its scripts over `ssh serval bash -s` and left no file.
- **Code and git:** no code was changed. Nothing was committed to `main`, and no pull request was opened.
- **Deviations:**
  - **Project name:** the temp project of G02 is named **P-Sync2**, not P-Sync. A P-Sync (T) has been on the server since the first run, so "the cache lists P-Sync" would be true before the sync and prove nothing.
  - **G06 at both sizes:** one job was made, in the 120x36 session. That session was resized to 150x42 for one capture and then back.

## Results

| Step | What | Result |
|---|---|---|
| G00 | Backup and start state | PASS |
| G01 | Build, install on both hosts, restart, sha256s, no `frame rate read again` | PASS |
| G02.1–3 | Sync with two client TUIs refreshing: `projects.cache` lists P-Sync2 at once and at every reading for a minute | PASS |
| G02.4 | `.projects.cache.lock`, `.requirements.cache.lock`, `.cameras.cache.lock`, empty | PASS |
| G03 | Zmag Contents pane in display-name order at both sizes | PASS |
| G04 | Encoder new-job list in display-name order; ↓ stops at the last | PASS |
| G05 | Library `d` "mag folder" rows keep the margin; the UUID is on its own rows | PASS (note 1) |
| G06 | Encoder status line at 120x36 and 150x42 | PASS |
| G07 | `mags show` rate line has `fps` | PASS |
| G08 | End state | PASS |

## Evidence

### G00 Backup and start state (`ev/g00.txt`, 11:19:16)

- **Build and data:** `magvault 0.1.0 (a42ac86)`, schema 10.
  - Counts: 18 mags, 6 projects, 38 clips, 22 encoder jobs, all done.
  - Clips by rate: `25/1` 2, `25/1i` 14, `50/1` 22.
- **Keys:** serihopper, magvault-client, rafiki, claude-vm.
- **zmag-02:**
  - `magvault zmags`: primary, here, mounted, ONLINE, 1.6 GB of 1.9 TB, 3 copies, auto-backup off.
  - `zmags status zmag-02`: ONLINE mirror, no known data errors, scan none yet. The drives are `ZC20L911 · 0x5000c500a280b904` and `314AKTRKFWCC · 0x5000039aabb80159`.
- **Service and config:**
  - The drop-in has `RuntimeDirectory=magvault`, `RuntimeDirectoryMode=0755` and `RestartPreventExitStatus=78`.
  - path.conf sha256 is `c72b6eb69e30174586f6da0eb737f672932486b485ea6de014334da3fe4376ae`.
- **dmesg:** no SATA, ata or amdgpu error lines. The last line is `[317869.443916]`.

### G01 Build and install (`ev/g01-build.txt`, `ev/g01.txt`)

- **Build:** on serval, `git checkout --detach 1d2da64…` and `cargo build --release` as magvault, from 11:19:28 to 11:25:15, rc 0.
- **Install:** at 11:25:21 on serval, then serve was restarted (pid 1456088). `magvault 0.1.0 (1d2da64)` on both hosts, and `status --check` ok.
- **sha256 of `magvault`:** `899c45daa5715b426513c51fe86790a745762a177fbaa5c90c16c119d749fdf7`. It is the same for the build, `/usr/local/bin/magvault`, `/proc/1456088/exe` and the client's `~/mvclient-serval/bin/magvault`. The client was installed before it was used.
- **`magvault-helper`:** unchanged, `156232619c0e128ebaa7a938aa09e1f4236b0401e42fe765d622925fcb292792`.
- **Log at the restart:** `serve stopped`, `encoder: GPU …`, `serve started (client commits)` and the events line. There is no WARN and no `frame rate read again` line.
- **The zfs WARN (finding 3 of the first run):** this stop had no zmag read running, so the fix of `1768994` was not exercised. It is not proved either way.

### G02 Sync and the project list (`ev/g02.txt`, `ev/g02-watch/`)

**Before the TUIs (11:25:37):** the client config folder held the first run's lock files and the stale `.people.cache.141369.8d611e7b.tmp`.

**At the first client start (11:25:46):** the client log says `left-over temp file removed: .people.cache.141369.8d611e7b.tmp`. The file is gone, and `.locations.cache.lock` and `.people.cache.lock` appeared.

**Set-up:**

1. Two client TUIs stayed on the dashboard (150x42 and 120x36) from 11:25:48 until after the last reading.
2. A third TUI (150x42, with the VG20 image as scan root) did the pull:
   - A new temp project P-Sync2, 25 fps (created 11:26:17), location Lake-Natron.
   - The Server target was set to off ("server later (mag stays pending)").
   - `p`, then "Already dumped…", answered "Pull again as a new mag".
   - Mag f1a4b9ca was ingested on the client at 11:26:54, server pending. The server log has only the client's forwarded WARNs.
   - That TUI was then quit.
3. A watcher (a 20 ms stat loop) saved a copy of `projects.cache` at every write, from 11:25:48 to 11:28:22.

**Sync:** `magvault sync` ran from 11:27:05 to 11:27:22.838, rc 0, "1 synced, 0 failed".

- The server log has `committed from client claude-vm … project P-Sync2` at 11:27:20, and the client log has `committed on the server` at 11:27:22.
- The client log then has `magcard now names it 2011_05_01_P-Sync2_VG20_Mag01`.

**Readings of `projects.cache`:**

| Reading | Time | Cache mtime | Lists P-Sync2 |
|---|---|---|---|
| before | 11:27:05.948 | 11:26:56.338 | no |
| at once | 11:27:22.855 | 11:27:22.550 | yes: `8b26892d-… \| P-Sync2 \| temp` |
| 10 s | 11:27:32.909 | 11:27:22.550 | yes |
| 20 s | 11:27:42.962 | 11:27:22.550 | yes |
| 30 s | 11:27:53.012 | 11:27:52.771 | yes |
| 40 s | 11:28:03.059 | 11:27:52.771 | yes |
| 50 s | 11:28:13.108 | 11:27:52.771 | yes |
| 60 s | 11:28:23.157 | 11:28:22.837 | yes |

**What the watcher saw:**

- 18 writes in all.
- The 11 writes up to 11:26:56.338 have no P-Sync2.
- All 7 writes from 11:27:22.241 on list it, from sync and from the two TUIs' refreshes at 11:27:52 and 11:28:22. No write after the commit put an older list back.

**Lock files (G02.4):** all are 0 bytes.

- `.projects.cache.lock`, `.requirements.cache.lock` and `.cameras.cache.lock` are there. They were made in the first run, and lock files are kept.
- So are `.locations.cache.lock` and `.people.cache.lock` (new in this build), `.dumps.txt.lock` and `.temp-projects.txt.lock`.
- No `.tmp` file is left.

### G03 Zmag manager contents

zmag-02's Contents pane lists `P-Close_VG20_Mag01`, then `ServalTest_A7III_Mag04`, then `ServalTest_A7III_Mag13`, at both sizes. P-Close's day (2011_05_01) comes before 2026_11_27.

### G04 Encoder new-job list

- At both sizes the list runs from `2011_05_01_ServalTest_VG20_Mag05` to `2026_11_27_ServalTest_FX6_Mag03`, in day order.
- 16 presses of ↓ left the cursor on FX6 Mag03 at both sizes.
- Under the list (new in `d32c893`): `Online mags with clips, of real projects: a temp project's mags wait for approval.` This answers the first run's question 1.
- Esc closed it with no job made.

### G05 Library d

At 120x36, with AX53 Mag02 (Ngorongoro-Crater) selected, "mag folder" reads ` 20261127_Ngorongoro-Crater_AX53_` / ` video_` / ` aafd189e-9f8a-4706-ad25-` / ` b2164fce5c9a`. Every row has the one-space margin, and the UUID is on its own rows, broken after a hyphen.

At 150x42 it reads ` 20261127_Ngorongoro-Crater_AX53_video_` / ` aafd189e-9f8a-4706-ad25-b2164fce5c9a`. The UUID fits on one row (note 1).

### G06 Encoder status line

- **The job:** custom job `3f123a51`, 1 clip of `2026_11_27_ServalTest_A7III_Mag10` (`20261127_Olduvai-Gorge_A7III_video_0633749d-…`), profile default-320p.
  - It was made from the 120x36 session at 11:30:00.
  - It started at 11:30:01 and was done at 11:30:12, on the CPU, in 10 s.
- **Confirm popup (120x36):** `Destination (fixed): custom_encode/20261127_Olduvai-Gorge_A7III_video_0633749d-d09d-4155-b3f4-` / `80f23f86eaa5/default-320p/`. It is wrapped after a hyphen, and the profile is whole.
- **120x36** (120 columns):

  `custom job 3f123a51 for …i-Gorge_A7III_video_0633749d… queued: 1 clip(s) to custom_encode/…/default-320p/ (not a proxy)`

  `custom job 3f123a51 for`, `queued: 1 clip(s)` and `(not a proxy)` are whole. The path reads `custom_encode/…/default-320p/`.
- **150x42** (the same session, resized; 134 columns):

  `custom job 3f123a51 for 20261127_Olduvai-Gorge_A7III_video_0633749d… queued: 1 clip(s) to custom_encode/…/default-320p/ (not a proxy)`
- The profile is no longer said twice on the line (`0c70852`).

### G07 mags show (`ev/g07.txt`)

- `2026_11_27_ServalTest_CX350_Mag01`: `rate     25i/50 fps`.
- `2026_11_27_ServalTest_A7III_Mag10` (one rate): `rate     50 fps`.
- `2011_05_01_P-Sync2_VG20_Mag01`: `rate     25i/50 fps`.

All rc 0.

### G08 End state (`ev/g08.txt`, 11:31)

- **Build and data:**
  - `magvault 0.1.0 (1d2da64)`, schema 10, `status --check` ok, `integrity_check` ok.
  - Counts: 19 mags (+1, P-Sync2 Mag01), 7 projects (+P-Sync2 (T)), 40 clips, 24 encoder jobs (+2: 320p `ec689242` for P-Sync2 and custom `3f123a51`, all done).
  - Clips by rate: `25/1` 2, `25/1i` 15, `50/1` 23.
  - copy_jobs: 3 done.
- **Keys:** as in G00.
- **zmag-02:** primary, here, mounted, ONLINE, 1.6 GB of 1.9 TB, 3 copies, auto-backup off. `zmags status zmag-02` is as in G00, and the snapshots view says "no snapshots".
- **Still there, as the plan says:** P-Sync2, its mag and the G06 job.
- **Config and system:**
  - sudoers.d is as in G00.
  - The drop-in has `RestartPreventExitStatus=78`. serve is active, pid 1456088, NRestarts 0.
  - path.conf's sha256 is `c72b6eb6…`, as in G00, and the `""` folder is still there.
- **sha256s:** `/usr/local/bin/magvault` and `/proc/1456088/exe` are `899c45da…`; the helper is `15623261…`.
- **Health file:** `state: ok`.
- **Serve log since the install:** one WARN of serve's own, the expected `project P-Sync2: Camera footage does not meet project requirements … frame rate mixed`. There is no ERROR.
- **dmesg:** 26 new lines after `[317869.443916]`, all `audit` (apparmor). There are no SATA, ata, ahci, amdgpu, error, reset or timeout lines.
- **On claude_vm:** the client TUIs were quit, the tmux server ended and the image detached. On serval, the `p5tui` tmux session (not this run's) was left alone.

## Screen review (§11)

- **Captures:** 13 screen states; `index.md` lists them.
- **Order:** every mag list seen is in display-name order.
- **Last run's display points, now fixed:**
  - The 120x36 status line (path kept, profile said once).
  - The confirm popup (wrapped after a hyphen).
  - The new-job list (it says which mags it offers).
- **New problems:** none seen.
- **Colour:** nothing wrong in the `.ans` status-line captures.

## Notes (no new findings)

1. **G05 plan wording** (the first run's finding 4): "At 150x42 it fits on one row" holds for the UUID, not for the whole folder name. The name is 74 characters and the Player pane about 46 columns wide. `presudo-serval-20261222.md` was not changed; `presudo2-serval-20261222.md` was not checked for it.
2. **The zfs WARN at serve stop** (the first run's finding 3) did not appear, but no zmag read was running at this run's one restart. A later run that stops serve during a zmag read would show the fix of `1768994`.

## Secret search

Before committing, the report, every capture, every `ev/` file and the G00 script were searched for:

- `PRIVATE KEY`;
- `BEGIN OPENSSH`;
- `AAAAC3NzaC1lZDI1NTE5`;
- `password` or `passwd` followed by `:` or `=` and a value.

**Nothing was found.** A `grep -F -f` against the real passwords was not possible: the tester holds none, and none was used. The fingerprints in `ev/g00.txt` and `ev/g08.txt` are `SHA256:` fingerprints, not keys.
