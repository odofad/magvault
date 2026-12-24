# Hardware test: closing Phases 5 and 7 on serval, 827ecb7, 21 December 2026

**Status: PASS with findings.** No blocking FAIL; every step that needs the `magvault` sudo password is **sudo: Wednesday**. Three steps FAIL as non-blocking (display only, no data risk): C02.3 (`d` cuts long locations), C03.5 (the plan's `| head -c 1` cannot reach the closed-reader path; the code path works with `| true`) and C03.6 / P05.4 (the footer stays "queued" after the copy is done). 17 findings, below.

- **Plan:** `docs/tests/plans/phase5-close-serval-20261222.md` (with P18–P27 of `docs/tests/plans/phase5-serval-20261216.md`; where they differ the close plan was followed).
- **Commit under test:** `827ecb75deff891a972e34b3ce722d258eb42727` (`827ecb7`, head of `main`; includes `1051e5a`). **Before:** `d183c52`.
- **Server:** serval (`ssh serval`). **Client:** claude_vm (`~/mvclient-serval`). Only these two hosts were used.
- **Tester:** a Claude bot on claude_vm, every step run and checked by itself. Times are UTC, 21 December 2026 (the run went from 20:43 to 21:46; the plan's file name is dated the 22nd, the run's date is the 21st).
- **Captures:** `docs/tests/assets/phase5-close-serval-827ecb7-20261221/` (`index.md` lists every capture and every tour state not captured). Evidence (command output) is in its `ev/` folder.
- **Backup:** `/home/magvault/backup-20261221-pre827ecb7/` on serval.

## Rules kept

- `/home/ubuntu/MAGVAULT_SERVAL_BRIEF.md`, `docs/testing-guidelines.md` §9–§11 and every "Out of bounds" rule of the plan.
- **No `zpool` command of any kind** was typed, read-only ones included. **No `zfs` command was typed** by hand, so the §10 ZFS snapshot of the database dataset was not taken (the plan's rule wins; the `sqlite3 .backup` copy was taken). No wildraid scrub. wildraid, its drives, the old pool `zmag`, the OS disks, sdm, sdo, mpathb, `/etc/multipath.conf`, sshd, `authorized_keys` and WireGuard were not touched. The mag folders zmag-02 held from before the wipe were not touched (no screen listed them: the Zmag manager and `zmags show zmag-02` list the database's copies only).
- **No password** was typed, written, put on a command line or in a file. Every magvault sudo popup met was left empty and closed with Esc (three: SMART, import, eject; C13), and `zmags eject` got an empty stdin (C09). No step needed the `magvault` sudo password.
- `/etc/sudoers.d/` was recorded at C00 and C14 and not changed.
- The card images were attached read-only (`losetup -r`, `mount -o ro`) and detached at the end.
- Nothing was deleted on serval. The two test keys of C03.5 were revoked (revoking keeps their history in the log). No code was changed; nothing was committed to `main`.
- **Not kept, once (slip, C06):** the plan allows `settings set bins` with the current value and with an empty value only. My first "empty value" went through `sudo -i`, which re-quotes arguments, so magvault got the two-character string `""`. It accepted it, saved `bins: ""` to path.conf and created an empty folder named `""` in `/home/magvault/config/`. I put the value back with `magvault settings set bins /srv/magvault/bins` at 21:14:10; path.conf is byte for byte the C00 backup again (sha256 `c72b6eb6…`); serve never restarted in between, so it never used the wrong root. The empty `""` folder was left in place (nothing is deleted on serval). The real empty value was then sent without `sudo -i` and was refused. Findings 3 and 4.
- Three more slips, all harmless and recorded: in C12 my first key sequence went to a tmux session name that does not exist (nothing was sent); in C13 the 120x36 admin session was left with an Encoder "New job" popup open behind several key presses (it was cancelled with Esc; the database shows no job from it); in C14 a dmesg filter wrote a scratch file `/tmp/.d` on serval and removed it in the same command (a file the test made, nothing of serval's).

## Results

| Step | What | Result |
|---|---|---|
| C00 | Backup and start state | PASS |
| C01 | Build, install, `RestartPreventExitStatus=78` | PASS |
| C02.1 | serve without a database exits 78, not restarted | PASS |
| C02.2 | Project manager log and mags counts | PASS |
| C02.3 | Library names whole; `d` keeps day and location | FAIL (non-blocking): names whole and in order; with `d` long locations are cut (finding 5) |
| C02.4 | PMHOME not offered in Targets | PASS |
| C02.5 | Sync refreshes the caches after its commits | PASS (proof gap, finding 7) |
| C02.6 | CX350 shows 25i, not 12.5i | PASS for the card preview and the CLI check; `mags show` has no frame rate; the plan's "meets 25 fps" is wrong for this card (finding 6) |
| C02.7 | Offline picker footer | PASS |
| C02.8 | `mags show` long path keeps two spaces | PASS |
| C03.1 | Dashboard ↑↓ and Enter | PASS |
| C03.2 | Health file, `status --check`, gate `health` | PASS (note: "serve not running" from the first second, finding 16) |
| C03.3 | Commit in `--version`, About from F2 in every help | PASS |
| C03.4 | D38 share line | PASS: no line; nothing on serval can share (reason below) |
| C03.5 | `keys generate … \| head -c 1` | FAIL as written (non-blocking): key added and kept; code path proved with `\| true` (finding 2) |
| C03.6 | P05.4 footer after a copy | FAIL (non-blocking): the copy is done and verified, the footer still says "queued" (finding 1) |
| C04 | Phase 5's state since 19 December | Recorded |
| C05 | P18 Logging and Library | PASS |
| C06 | P19 bins, logs, settings | PASS (slip above; finding 3) |
| C07 | P20 zmags views and requests | PASS |
| C08.1 | P21.1 `zmags status`, P21.2 `zmags drives` | PASS (finding 15) |
| C08.2 | P21.3–P21.6 | sudo: Wednesday |
| C09.1 | P22.3 eject refused before sudo | PASS |
| C09.2 | P22.1–P22.2 | sudo: Wednesday |
| C10 | P23 zmags new refusals | PASS |
| C11 | P24 snapshots | sudo: Wednesday |
| C12 | P25 producer | PASS (finding 4) |
| C13 | P26 screen tour | Done: 102 states captured, the rest listed in `index.md` with why; screen review below |
| C14 | P27 end state | PASS |

## Evidence

### C00 Backup and start state (20:43)

Backup in `/home/magvault/backup-20261221-pre827ecb7/`: `magvault` (sha256 `2f2569e5…`, d183c52), `magvault-helper` (`f3958def…`), the config folder, `etc-magvault`, the unit and its drop-in, and `magvault.sqlite` from `sqlite3 .backup` (integrity ok, schema 10, sha256 `31ae8b57883b379ccebbe41f2248206dd04724df3041fafe77ec86062bee5424`). No ZFS snapshot (no `zfs` typed by hand).

Start state (`ev/c00.txt`): build `magvault 0.1.0 (d183c52)`, schema 10; 14 mags (13 ServalTest, 1 P-LetGo (T)), 3 projects (Unassigned, ServalTest, P-LetGo (T)), 30 clips, 13 encoder jobs all done, queue running. Locations: 5 in use and Test-Retire retired; people: Anna W Kirui, John Smyth. Keys: serihopper, magvault-client, rafiki, claude-vm. zmags: zmag-02 primary, here, mounted, ONLINE, 1.5 GB of 1.9 TB, 0 copies; auto-backup off; no copies, pulls or bin. No exports. Profiles: 10 camera, 3 encoder (default-320p-gpu, default-320p, hevc-hq), no `p5-*`. `/etc/sudoers.d/`: README, llm_runner, llm_runner_reset, llm_runner_setup, magvault-test, magvault-zmag, serval-test-nopasswd, zfs (unchanged at C14). The unit's drop-in had the two `RuntimeDirectory` lines only. dmesg: 1473 lines; the only error-like line in the SATA/amdgpu filter is `[39.242138] amdgpu … Failed to setup vendor infoframe on connector DP-2: -22` from boot (`ev/c00-dmesg-base.txt`).

### C01 Build, install, unit setting (`ev/c01.txt`)

1. Built on serval 20:43:22–20:49:07 (5 m 44 s, rc 0). Installed at 20:50:16. sha256: `magvault` `2997346c991ee2beea15aedce121c307bc723aa973a6ed3003923297521147fb` (build, `/usr/local/bin`, `/proc/<serve pid>/exe`, and the client's `~/mvclient-serval/bin/magvault`); `magvault-helper` `156232619c0e128ebaa7a938aa09e1f4236b0401e42fe765d622925fcb292792`. `magvault --version`: `magvault 0.1.0 (827ecb7)` on both hosts. `status --check`: ok. Schema 10.
2. `printf '[Service]\nRuntimeDirectory=magvault\nRuntimeDirectoryMode=0755\nRestartPreventExitStatus=78\n' | sudo systemctl edit --stdin magvault-serve`, `daemon-reload`, restart: `RestartPreventExitStatus=78` is in `systemctl show`; serve pid 1200433.

### C02 The step 7 fixes

1. **PASS** (`ev/c02-1.txt`). Serve stopped, database renamed to `magvault.sqlite.aside`, serve started: it exits with status 78/CONFIG, `NRestarts=0`, state failed. One ERROR `no database at /srv/magvault/db/magvault.sqlite: run \`magvault init\` (check path.conf if it should be there)`; no second ERROR in the next 35 s. File renamed back, serve started at 20:51:22; mags listed; integrity ok.
2. **PASS** (`ev/c02-2.txt`, `cap-projects-servaltest-*`). ServalTest at both sizes: 2 log lines, then `… 11 older line(s): magvault projects show ServalTest --all` (13 lines in all, as `--all` prints). `Mags (13)` on screen; at 120x36 the list ends `… 6 more: the Library, or magvault mags --project`. The wide pane (150x42) also shows 2 lines, within the plan's "up to 4". `magvault projects show ServalTest` prints 8 lines and `… 5 older line(s)`; `--all` prints 13.
3. **FAIL (non-blocking)** (`cap-library-servaltest-*`, `cap-library-servaltest-d-*`). Every mag reads whole at 120x36 (`2011_05_01 VG20 Mag05` … `2026_11_27 FX6 Mag03`) and the order is display-name order, the same as `magvault mags --project ServalTest`. With `d`, the day is kept but long locations are cut: `20150101_Ngorongoro-Crat…` at 150x42, `20261127_Olduvai-Gorg…` and `…Ngorongoro-C…` at 120x36. Finding 5.
4. **PASS** (`cap-ingest-scanroots-150x42`). With `MAGVAULT_SCAN_ROOTS` on the image folder: "7 card(s) detected"; Targets has no PMHOME entry at 150x42 or 120x36.
5. **PASS** (`ev/c02-5.txt`, `cap-ingest-new-temp`, `cap-ingest-ready-pclose`, `cap-ingest-pulled-pclose`). Temp project P-Close (25 fps) made in the client TUI; the VG20 image pulled into it (redump question answered), location Maasai-Mara, server target on. The mag `20110501_Maasai-Mara_VG20_video_1d9f8d8d-111b-430c-a0d5-5acdb7967df8` was committed during the pull (20:53:56). `magvault sync` then: `0 synced`; `projects.cache` (written 20:53:59 UTC) lists P-Close, P-LetGo and ServalTest. Because the commit happened in the pull, this sync had no commit of its own: finding 7.
6. **PASS for 25i** (`ev/c02-6.txt`, `cap-ingest-cx350-preview-150x42`). The client's card preview of the CX350 image: `Frame rate 25i mixed (project requires 25 fps)`, `4K mixed`; the CLI check: `card 25i mixed · 4K mixed`, `frame rate mixed: 50 fps, 25i`. No `12.5i` in new probes. `magvault mags show` has no frame-rate field, so it cannot show 25i. The card does not meet 25 fps: its two MOV clips are 3840x2160 at 50 fps, so the plan's "meets it" does not hold for this card. The Project manager still shows `12.5i/25i/…` for the CX350 mag ingested before the fix (stored data). The CLI ingest stopped with `confirmation needed but stdin is not a terminal`; nothing was copied. Finding 6.
7. **PASS** (`cap-cdash-unreachable-120x36`, `cap-ingest-offline-picker-120x36`). With the stand-in `ssh` early in PATH for that one client session (exits 255, "No route to host (test stand-in)"; no network change): `○ server offline`; the Location picker's footer reads `this client's list, synced 21/12/2026 22:54: connect and sync for the server's · Enter pick · Esc cancel` (client local time, UTC+2); Targets `Server offline — the mag waits locally`.
8. **PASS**. `magvault mags show` of the CX350 mag: `PRIVATE/PANA_GRP/001RBQAM/A039C001_261127_L34B.MOV  320p ready`, two spaces before the state.

### C03 Built since caa16e6

1. **PASS** (`cap-dash-idle-*`, `cap-dash-selected-*`). ↓ ↓ moves `▶` to `l Library`; Enter opens the Library at both sizes; `t` still opens the Encoder.
2. **PASS** (`ev/c03-2.txt`, `cap-dash-health-problem-*`, `cap-cdash-serve-stopped-*`). `/run/magvault/health` rewritten 20:55:25 → 20:56:27, starts `format: app-health/1`, `state: ok`; `status --check` prints `ok`, rc 0 (admin and producer). The gate's `health` (from claude_vm with the client key) answers the same format, `state: ok`. Serve stopped 20:57:38: `/run/magvault` is removed at once (systemd `RuntimeDirectory`), so `status --check` says `problem: serve not running`, rc 1, from the first second, and the gate's `health` says `state: problem` / `problem: serve not running` (rc 0). At +5 min (21:02:45): still `serve not running`, rc 1. Serve started 21:02:47; ok again. Finding 16.
3. **PASS** (`cap-about-*`, `cap-cabout-*`). `magvault --version`: `magvault 0.1.0 (827ecb7)` on both hosts. The server's F1 help has `F2 About Magvault`; About reads "Version 0.1.0, built from commit 827ecb7 of 2026-12-21", with the licence, 163 crates by licence and the tools; it opens from the Dashboard's and the Encoder's help. The client's About opens from the dashboard's and Ingest's help at both sizes.
4. **PASS** (`ev/c03-4.txt`). The health file has no `dataset shared` line, and nothing on serval can share a root: smbd and nmbd are inactive, nfs-kernel-server is not installed, there is no `/etc/exports`. magvault's own check reads `sharesmb`/`sharenfs` of the root datasets (run by magvault itself, not typed).
5. **FAIL as written (non-blocking)** (`ev/c03-5.txt`). `magvault keys generate p5-close-test | head -c 1 >/dev/null`: pipe status `0 0`; the key was added (SHA256:SE+xGOE+2ZoPE7jTnXiMPgwq17qBRLMPMKh3TEuDris) and stayed in `magvault keys`. The private key fits in the pipe buffer, so the write succeeds before `head` exits. Revoked by hand: `magvault keys revoke p5-close-test --yes` (21:04:20, logged). Second try, `magvault keys generate p5-close-test-b | true`: `private key … discarded, not written; its public key is revoked`, `error: … Broken pipe (os error 32)`, pipe status `1 0`; `key-add` and `key-revoke` both logged at 21:04:31. `magvault keys` is as in C00. No `PRIVATE KEY` text in the evidence. Finding 2.
6. **FAIL (non-blocking)** (`ev/c03-6.txt`, `cap-zmag-selected-*`, `cap-zmag-copy-queued-150x42`, `cap-zmag-copy-running-*`, `cap-zmag-copy-done-*`). In the Zmag manager, `c` on Mag13 (`85b81c36`, 97.6 MB): footer `copy of 20261127_Serengeti_A7III_video_85b81c36-… to zmag-02 (primary) queued: rsync of the whole mag, then a hash check`. Log: queued 21:04:57, started 21:05:00, `copied to zmag-02 and verified (copy 1)` 21:05:03, event 30. The Copies pane then says `No copy running.` and `last: ServalTest…Mag13 → zmag-02 done`, but at 21:08:19 the bottom status line still said `queued`. The `copy_jobs` row is `done`. Finding 1. zmag-02 showed `1.5 GB used of 1.9 TB · 0 mags` before the copy: the folders from before the wipe are not listed.

### C04 Phase 5's own state since 19 December

- The client is claude_vm (`~/mvclient-serval`, key label `claude-vm`), in serihopper's place; serihopper was not used. Its key is still listed (`serihopper`), as at C00.
- serval was wiped on 21 December. Gone: the P5-cuts export (C00 had no exports; `P5-close` was made in C05 in its place), the logging changes of P15/P16 (no clip had a description, tag, person, rating or field time at C00; C05 typed into a field and discarded it), and the `p5-*` profiles (C00 has the stock 10 camera and 3 encoder profiles).
- Today's data was used instead: project ServalTest (13 mags from 13:58–19:05), temp P-LetGo (T) and, from C02.5, temp P-Close (T); zmag-02 (made after the wipe; 0 copies at C00).

### C05 P18 Logging and Library (**PASS**)

Logging at both sizes: the mags list, a clip's Description being edited, the "Unsaved change" popup (`d` discarded it; the database still has no description) (`cap-logging-*`). Library at both sizes: nothing open, ServalTest's mags and clips (`cap-library-*`). No export existed, so `P5-close` was made: in ServalTest's first mag (2011_05_01 VG20 Mag05), `a` on `MP_ROOT/100PNV01/M2U00001.MPG`, name `P5-close` → `export P5-close created for ServalTest · … added to P5-close (1 clip(s))`; `a` on `PRIVATE/AVCHD/BDMV/STREAM/00000.MTS` → `(2 clip(s))`; Export list `warm 2 cold 0 pulling 0`; `e` → `export P5-close started: 2 warm clip(s) (the media copy comes later)` at 21:12:36. The 120x36 session was not used to add the clips again (the export keeps two clips), so the export-open and export-started states are captured at 150x42 only.

### C06 P19 bins, logs, settings (**PASS**; `ev/c06.txt`, `ev/c06-follow.txt`)

- `magvault bins`: `P5-close  ServalTest  2026-12-21  warm  2 warm`. `bins show P5-close`: folder `/srv/magvault/bins/P5-close`, created 21:10:52 by magvault, started 21:12:36, status warm (2 warm), both clips, on disk `exportcard.txt`, `exportcard.txt.backup` and the mag folder `(no files yet)`.
- `logs --module zmag --lines 5`: the C03.6 copy lines and older zmag lines. `logs --level WARN --lines 15`: WARN lines only (client warnings forwarded from claude-vm, project requirement warnings).
- `timeout 40 magvault logs --follow --module encoder` from 21:23:19, while custom job 48d8c887 ran (C13): it printed the encoder history and then the `job-new` / `started` lines.
- `magvault settings`: 8 roots, all ok.
- `settings set bins /srv/magvault/bins </dev/null` → `error: nothing changed: each root already has that value`, rc 1. **PASS.**
- `settings set bins ""`: the slip described under "Rules kept" first (finding 3); the real empty value (`sudo -n -u magvault -H /usr/local/bin/magvault settings set bins "" </dev/null`) → `error: bins: a path is required; nothing was sent`, rc 1. **PASS.** path.conf is the C00 file (sha256 `c72b6eb69e30174586f6da0eb737f672932486b485ea6de014334da3fe4376ae`).
- Client (claude_vm): `magvault settings` (proxy_cache `created by the save`, server_host 10.66.0.9 ok, server_user magvaultclient ok) and `magvault logs --lines 5` (the C02.5 sync and ingest lines).

### C07 P20 zmags views and requests (**PASS**; `ev/c07.txt`)

`zmags`, `zmags mags`, `zmags show zmag-02`, `zmags bin` all answered (bin empty). `zmags copy 2011_05_01_P-Close_VG20_Mag01 zmag-02` (today's mag `1d9f8d8d`) → queued 21:14:43, started 21:14:46, `copied to zmag-02 and verified (copy 1)` 21:14:49. Again → `error: 2011_05_01_P-Close_VG20_Mag01 is already on zmag-02`, rc 1. `zmags evict 2026_11_27_ServalTest_A7III_Mag13` → `error: … has 1 zmag copy(ies); evicting needs two`, rc 1. `zmags auto on` (21:14:52) → `auto-backup on: …`; `zmags auto off` (21:14:53) → `auto-backup off: copies only when asked (c)`. 20 s later no copy had been queued (copy_jobs: 2 done). zmag-02: 2 copies, 1.6 GB used.

### C08 P21 (`ev/c08.txt`)

1. **PASS.** `zmags status zmag-02`: ONLINE, mirror, `No known data errors`, drives `sdb` and `sdd` ONLINE 0 0 0 (finding 15). `zmags drives`: `no raw, unused drives`.
2. **sudo: Wednesday:** P21.3–P21.6.

### C09 P22 (`ev/c09.txt`)

1. **PASS.** `magvault zmags eject zmag-02 </dev/null` → `error: Eject zmag-02 needs the sudo password: on the terminal, or one line on stdin; nothing was run`, rc 1; zmag-02 still here, mounted, ONLINE.
2. **sudo: Wednesday:** P22.1–P22.2.

### C10 P23 (**PASS**; `ev/c10.txt`)

`zmags new sdzz --role backup` → `error: sdzz is not a raw, unused drive here (see \`magvault zmags drives\`)`, rc 1. `zmags new sdzz` → `error: zmags new needs --role primary|backup`, rc 1. No wildraid drive was named; nothing was erased.

### C11 P24 snapshots

**sudo: Wednesday**, all of it. The snapshot screen shows `no snapshots` (`cap-zmag-snaps-list-*`).

### C12 P25 Producer (**PASS**; `ev/c12.txt`)

As `magvault-producer`: `magvault keys` → `error: client keys are the admin's (the account serve runs as); this account cannot grant or revoke access`; `profiles` → `error: camera and encoder profiles are the admin's …`; `zmags import` → `error: the Zmag manager is the admin's (the account serve runs as)`; `settings set bins x` → `error: bins: cannot be created: /home/magvault/config is not writable; nothing was sent` (refused, but not for the role: finding 4); all rc 1, path.conf unchanged. `logging` and `mags` list the mags. In the TUI (`cap-dash-producer-*`): the dashboard hides the admin modules; `p`, `k`, `s` and `z` each open an "any key closes" notice (Profile Editor, Key module, Settings, Zmag manager are the admin's). `l` in the Project manager opens Locations and people (`cap-projects-lists-producer-*`). Settings does not open for a producer at all, so its Ctrl+L cannot be reached (refused by the Settings notice). Ctrl+L on the producer's dashboard opened the Library, as `l` does (finding 14).

### C13 P26 Screen tour

Every state reachable on serval and claude_vm within the plan's bounds was captured, at both 150x42 and 120x36 unless `index.md` says otherwise, plus the C02 and C03 screens: 102 states, 191 text captures and 32 ANSI captures. `index.md` lists them, and every state of `docs/screen-tour.md` not captured, with why (mostly: no USB drive, no raw drive, one zmag only, no snapshot, no evicted mag, sudo: Wednesday, or the state would change data the plan keeps). To reach the Encoder's running and waiting states, two custom jobs were queued (hevc-hq on Mag13, default-320p on Mag04; output in `custom_encode/<mag>/<profile>/`, not proxies). All popups that could change data were cancelled: new / edit project (invalid names, refused), merge, close, key revoke, profile new / duplicate / delete, Settings edits (discarded, path.conf and the client's path.conf unchanged), Prepare, the export name in another project (refused). The client Library pulled Mag05's two proxies into claude_vm's cache.

### C14 P27 End state

**PASS** (`ev/c14.txt`, 21:44:08).

1. Recorded as in C00: build `magvault 0.1.0 (827ecb7)`, `status --check` ok, schema 10, integrity ok. 15 mags (C00's 14 and P-Close's `2011_05_01_P-Close_VG20_Mag01`), 4 projects (with P-Close (T)), 32 clips, 16 encoder jobs, all done (C00's 13, P-Close's 320p job, and C13's custom jobs 48d8c887 hevc-hq on Mag13 and b49385ed default-320p on Mag04, both done at 21:43), queue running. Locations and people as in C00. `/etc/sudoers.d/`: the same 8 files, sizes and times. Serve pid 1203925, `NRestarts=0`; sha256 of `/usr/local/bin/magvault` and `/proc/1203925/exe` `2997346c…`, helper `15623261…`. The health file: `format: app-health/1`, `state: ok`. path.conf is the C00 file (`c72b6eb6…`); the empty folder `/home/magvault/config/""` from the C06 slip stays.
2. zmag-02: primary, here, mounted, ONLINE, 1.6 GB of 1.9 TB, 2 copies (Mag13 from C03.6, P-Close's Mag01 from C07); auto-backup off; no copies under way, no pulls, bin empty.
3. `magvault keys`: serihopper, magvault-client, rafiki, claude-vm, as in C00 (the C03.5 keys revoked).
4. Profiles: the 10 camera and 3 encoder profiles of C00, no `p5-*` file. The `P5-close` export (2 warm clips), P-Close (T) and its mag stay.
5. dmesg: the buffer has wrapped (1270 lines now, 1473 at C00), so the lines after C00's last line (`[265310.577559]`) were read: 192 new lines, all `audit` / `kauditd_printk_skb`; no SATA, ata, ahci or amdgpu line and no error-like line. No wildraid scrub was run.
6. The unit's drop-in keeps `RuntimeDirectory=magvault`, `RuntimeDirectoryMode=0755` and `RestartPreventExitStatus=78` (`systemctl show`: `RestartPreventExitStatus=78`).

On claude_vm: the eight card images were unmounted and their loop devices detached (`losetup -a` empty); the test's tmux sessions were closed. The client's path.conf is unchanged; its proxy cache holds Mag05's two proxies from C13.

## Screen review

Every capture was read. Where something is wrong:

- `cap-zmag-copy-done-*`: the bottom status line still says `queued` after the copy is done and verified (finding 1).
- `cap-zmag-selected-*`, `cap-zmag-copy-*`, `cap-zmag-main-*`, `cap-sudo-popup-*`: mag names cut to `ServalTest…Mag13`, `P-Close_VG…Mag01`; the day and camera, which tell mags apart, are lost (finding 8).
- `cap-library-servaltest-d-*`: folder names with `d` cut the location (finding 5).
- `cap-logging-mags-*`: mags are named `ServalTest_FX6_Mag03`, not `<day> <camera> <MagNN>` as in the Library, and are not in display-name order (finding 9).
- `cap-projects-close-confirm-*`: `c` on P-Close (T), which has 1 mag, offers `Close P-Close (T)? … [ y Send to serve ]` while the Details pane says `c close (empty only)` (finding 10).
- `cap-cdash-stale-committer-*`: the client dashboard still said `◐ server up, committer down` at 21:34, 32 minutes after serve came back (finding 11).
- `cap-cdash-help-*`: the left pane says `g l h s: later phases`, but `l` Library and `s` Settings work (finding 12).
- `cap-dash-producer-s-*`: Settings is refused for a producer; `docs/screen-tour.md` lists "as a producer (read-only)" (finding 13).
- `cap-zmag-health-online-*`: drives shown as `sdb` / `sdd` only, no serial (finding 15).
- `cap-encoder-running-150x42`: the bottom status line is cut at the edge (`… to custom_en`); it is the job-queued message, whole in the log (finding 17).
- `cap-settings-refused-*`, `cap-csettings-refused-*`: the row's `✖` message is cut (`whic…`), but the Validation pane shows it whole at both sizes: no defect.
- `cap-library-export-name-refused-*`: the Player pane's copy of the refusal is cut (`pick a…`); the popup shows it whole: no defect.

No text overlapped a border, no colour contradicted its meaning in the ANSI captures, and no destructive choice was preselected (every confirm defaults to cancel: `y` / Enter to act, Esc / `n` cancels).

## Findings

1. **Zmag manager: the footer stays "queued" after the copy is done (P05.4, C03.6).** The Copies pane says done; the bottom status line keeps `copy of … queued` until a key is pressed. `src/tui/server/zmag/mod.rs` calls `settle_copy_status` only in `perform` for `ZAct::Load`, so the periodic refresh never settles it. *Fix:* call `settle_copy_status` after every data refresh (or when the watched `copy_jobs` row leaves queued/running), and replace the line with `copy of … to zmag-02 done`.
2. **C03.5 cannot be triggered with `| head -c 1`.** The private key fits the pipe buffer, so the write succeeds before the reader closes; the key stays granted. With `| true` the code does what the plan expects (discarded, revoked, logged). *Fix:* in the plan, use `| true` (or `| (exec <&-)`); optionally, in `keys generate`, treat a non-terminal stdout as "print only if the whole key is flushed" and fsync/close-check the pipe.
3. **`settings set` accepts a quoted string as a root, saves it, and creates the folder.** `settings set bins '""'` (the two characters `""`) saved `bins: ""` to path.conf, which reads like an empty value, and created `/home/magvault/config/""`. *Fix:* refuse root values with quote characters (and probably any relative path for the data roots mags/proxies/bins/db/logs/custom_encode); do not create a root folder when only path.conf is saved, or say that it was created.
4. **A producer's `settings set` is refused for the wrong reason.** `error: bins: cannot be created: /home/magvault/config is not writable` instead of the role refusal the other admin commands give, and it tries to create the folder first. *Fix:* check the role first: `error: settings are the admin's (the account serve runs as); this account cannot change path.conf`.
5. **Library `d`: long locations are cut** (`20150101_Ngorongoro-Crat…`, `20261127_Olduvai-Gorg…`). *Fix:* with `d`, cut the UUID tail first (`…_video_0a7e3094…`) and keep day, location and camera whole, or wrap.
6. **CX350: no frame rate in `mags show`; old mags keep 12.5i; the plan's "meets 25 fps".** `mags show` has no frame-rate field, so step 6 cannot be checked there; the Project manager shows the stored `12.5i/25i/…` for the mag ingested before the fix; the CX350 card has two 50 fps MOV clips, so it never meets 25 fps. *Fix:* add a frame-rate line to `mags show`; offer a re-probe (or a migration) for stored 12.5i values; correct the plan's expectation (or check a CX350 card with 25i clips only).
7. **C02.5 does not prove "read after the commit within the same sync".** The client commits during the pull when the server is a target, so the following `sync` had nothing to commit. *Fix (plan):* pull with the server target off (or offline), then `sync` and check `projects.cache`'s time against the commit line.
8. **Zmag manager names: `ServalTest…Mag13`.** The middle cut drops the day and camera. *Fix:* use the display name `<day> <camera> <MagNN>` as the Library does, and cut the project first.
9. **Logging: mags list uses `ServalTest_FX6_Mag03` and is not in display-name order.** The CLI `logging` and `zmags mags` lists are not in display-name order either. *Fix:* the same display name and sort as the Library and `mags --project`.
10. **Project manager: `c` on a temp project with mags asks "Close …?".** Details says `c close (empty only)`. The confirm was cancelled, so whether serve then refuses was not tested. *Fix:* refuse in the TUI before the confirm (`P-Close (T) has 1 mag: merge or approve it first`), as the CLI rule says.
11. **Client dashboard status does not refresh by itself.** `◐ server up, committer down` stayed from 20:58 until `r` at 21:34; serve was back at 21:02:47. *Fix:* poll the server state on a timer (30–60 s) while the dashboard is shown.
12. **Client dashboard text `g l h s: later phases`** while Library and Settings work. *Fix:* `g h: later phases`.
13. **`docs/screen-tour.md` Settings "as a producer (read-only)"**: the build refuses Settings with a notice. *Fix:* the doc, or a read-only view as the doc says. Also, the Library's "export name popup with existing exports listed" lists only the selected project's exports (P-Close had none); say so in the doc.
14. **Ctrl+L on the server dashboard opens the Library** (the letter is taken without its modifier). *Fix:* ignore letter keys with Ctrl on the dashboard (or give Ctrl+L its own meaning there).
15. **`zmags status` and the pool health screen name drives by `sdX` only**, and `zmags status` prints an empty `scan` row. *Fix:* add the serial (and WWN) beside each drive; print `scan none yet` as the TUI does.
16. **Health: "serve not running" from the first second, not after 5 minutes.** `/run/magvault` is a `RuntimeDirectory`, removed when serve stops, so the health file is gone at once. This is right; the plan's "after 5 minutes" describes the stale-file case, which cannot happen with this unit. *Fix (plan/docs):* say so in `docs/formats.md` "Health file".
17. **Status line cut at the screen edge** (`cap-encoder-running-150x42`: `… to custom_en`). *Fix:* wrap the status line to two rows, or cut the path in the middle.

Observations, not findings: the server log has the client's warnings twice at 21:02:47 (the two client TUIs each forwarded their own); on serval a tmux session `p5tui` from an earlier run still runs `magvault ui` as magvault (started about 3 days ago, on the old binary); it was not touched. The client's project picker still offers `P7-Temp (T) · local` from Phase 7.

## sha256

| File | sha256 |
|---|---|
| serval `/usr/local/bin/magvault` (and the build, `/proc/<serve pid>/exe`) | `2997346c991ee2beea15aedce121c307bc723aa973a6ed3003923297521147fb` |
| serval `/usr/lib/magvault/magvault-helper` | `156232619c0e128ebaa7a938aa09e1f4236b0401e42fe765d622925fcb292792` |
| claude_vm `~/mvclient-serval/bin/magvault` | `2997346c991ee2beea15aedce121c307bc723aa973a6ed3003923297521147fb` |
| backup `magvault` (d183c52) | `2f2569e51fe5d269ce114e6153c013b056bceceb4d5dabdd6e97a1096a51bd7f` |
| backup `magvault-helper` (d183c52) | `f3958def4a25bfe878690313a7d608e5674d25c17885468cfaa2b45d1f4808e3` |
| backup `magvault.sqlite` | `31ae8b57883b379ccebbe41f2248206dd04724df3041fafe77ec86062bee5424` |

## For Wednesday (sudo)

C08.2 (P21.3–P21.6: SMART, self-test, scrub of zmag-02, the wrong password), C09.2 (P22.1–P22.2: eject and import with the password), C11 (P24, all). The TUI's sudo popups for SMART, import and eject were reached and closed empty with Esc (`cap-sudo-popup-*`).

## Secret search

Before committing, the report, `index.md`, every capture and every evidence file were searched with `grep -rlE "PRIVATE KEY|BEGIN OPENSSH|BEGIN RSA|password *[:=] *[^ ]|MV_SUDO_PW=|AAAAC3NzaC1lZDI1NTE5"` and for long base64 runs. The only hits are this report's own words (`PRIVATE KEY` in C03.5's text, and magvault's message `needs the sudo password: on the terminal …` in C09 and `ev/c09.txt`); no key material and no password. The §10 `grep -F -f` search against a file holding the `magvault` sudo password was not run: this run never had the password (no step needed it), so no such file exists and none was made. The captures show the repository URL in the About popup (`https://github.com/odofad/magvault`), which is the project's own public source line.
