# Phase 7 steps 2–6 at `80f08bb` on **serval**, 2026-12-20

- **Status:** **PASS with findings. No blocking FAIL.** Three non-blocking FAILs, all display or command output: P06.2, P06.6 and P10.1. Two sub-steps SKIPPED: P09.2 and P11.3. P10.2 could not be tested.
- **P04.5** used serval's pre-test database instead of elever's, at Wium's request (elever is no longer part of this test). D3's run on elever's own data is therefore not done.
- **Machines:** server serval; client claude_vm, in place of the magvault-client VM on dora.
- **Date:** 2026-12-20, 18:38–19:02 UTC; P11.7 and P11.8 at 19:12–19:20 UTC; P04.5 at 20:47 UTC (SAST is UTC+2). All times below are UTC.
- **Tester:** Claude on claude_vm, for Wium. Each step was run and checked directly; there was no LLM runner.
- **Commit:** `80f08bb869a1ebbde6b46280f73d3fcc89e35561` (head of `main`; its code is `b0a65ae`, the difference is only the plan). Before: `caa16e6`, schema 5.
- **Plan:** `docs/tests/plans/phase7-names-serval-20261220.md`. **Captures:** `docs/tests/assets/phase7-names-serval-80f08bb-20261220/` (see its `index.md`).

## Rules kept, and the slips

- Not touched: wildraid's drives (apart from P00's database snapshot and normal magvault data), the old pool zmag, the OS disks, orphan mag folders, sshd, WireGuard, `/etc/multipath.conf`, sdm, sdo, Z1Z91EMK, elever, dora and the production hosts.
- `~magvaultclient/.ssh/authorized_keys` was not changed (last modified 2026-12-16). The client's key was added through the Key module: `magvault keys add claude-vm`, 18:45:23.
- No `zpool import`/`export`, `zfs destroy`, `rollback` or `receive -F` was typed. The only `zfs` command was P00's snapshot.
- zmag-02's drives were checked by serial and WWN at 18:51:11, before anything was written to it.
- No code, `path.conf` root or `magvault.conf` was changed on serval. On the client only, `server_key` in the test config points to this machine's key.
- The `magvault` account's sudo password was typed twice, by Wium, into magvault's own popup in tmux (the eject and the import). The tester never had it, sent no keys and read no screen between opening each popup and Wium's word that it was done. Nothing logged the tmux session. serval's `serval` account has passwordless sudo.
- zmag-02's serials and WWNs were checked again before the eject (19:12:34) and before the import (19:15:55).
- **Slip 1.** In the Encoder screen I pressed `r`, meaning refresh. There it is *retry*, so the old cancelled job `81a37d42` was queued again. The queue was paused and nothing ran. I cancelled it at 18:48:39. Its finished time changed from 18 December 22:19:56 to that time.
- **Slip 2.** While capturing the eject popup I pressed `y`, expecting a question. The popup was already the password field, so `y` became one dot in it. Esc cancelled it, and nothing was run.
- **Slip 4.** P04.5's scratch configs kept the live `telemetry_live: /dev/shm/magvault-telemetry.json`, against P04.1's rule; my substitution only replaced `/srv/magvault`. No effect: only the config parser reads that key, and the file does not exist on serval (checked 20:48:07).
- **Slip 3.** Some keys meant for the Zmag manager went to the Dashboard and the Profile Editor. Nothing was saved: no profile or config file has a new modification time. The captures were taken again.

## Result

| Step | Result |
|---|---|
| P00 Backup | **PASS** |
| P01 Start state | **Done** |
| P02 Build and install | **PASS** |
| P03 The upgrade | **PASS** (schema 5 to 9) |
| P04 `db-migrate` by hand | **PASS** 1–5 (5 on serval's pre-test database, not elever's) |
| P05 Mag cards | **PASS.** The camera part of a name is the profile id (finding 1) |
| P06 Names on every screen | **PASS** 1, 3, 4, 5. **FAIL (non-blocking)** 2 (findings 3, 4) and 6 (finding 2) |
| P07 The client | **PASS.** The number came back one sync earlier than the plan says |
| P08 Temp mag's 320p job | **PASS** |
| P09 Merge queues nothing new | **PASS** 1, 3, 4. **SKIPPED** 2: no old temp mag without a job |
| P10 Project manager's right pane | **FAIL (non-blocking)** 1 (findings 5, 6). **PASS** 3, 4. 2 **not testable**: no cold mag |
| P11 `z`, a project to a zmag | **PASS** 1, 2, 4–8. **SKIPPED** 3 (every project fits) |
| P12 The producer has no `z` | **PASS** |
| P13 Screen tour | **Done** for what could be reached; the rest is listed in `index.md` |
| P14 End state | **Done** |

## Evidence

### P00 Backup
`/home/magvault/backup-20261220-pre80f08bb/` holds both binaries, `config/`, `etc-magvault/`, the serve unit with its override, and `magvault.sqlite` (made with `.backup`, integrity `ok`). Snapshot: `wildraid/magvault/db@pre-80f08bb`, 18:38.

### P01 Start state
- Schema 5. 6 mags, 17 clips, 2 projects, 8 encoder jobs (3 for `3687d233`, 1 for each other mag).
- ServalTest (real, open) had 5 mags; CliTest_20261220 (real, closed) had 1. There was no temp mag. All six cards were `magvault-magcard/1`.
- The encoder queue was running. wildraid and zmag-02 were ONLINE. zmag-02 was mounted, with 2 copies. zmag-01 was forgotten. Auto-backup was off.

### P02 Build and install
- Built on serval in 5 min 33 s. serve restarted at 18:44:14; `magvault 0.1.0 (80f08bb)`; `status --check` gives `ok`, rc 0.
- `/usr/local/bin/magvault`, `/proc/735228/exe` and the client's binary have the same sha256. The queue was paused at 18:44:18.

### P03 The upgrade
- Schema 9, `integrity_check` `ok`, `foreign_key_check` empty.
- Still 6 mags, 17 clips and 8 jobs. 3 projects: the new one is Unassigned, with the id and kind the plan names.
- Each mag has one active link, to its old project. ServalTest is numbered 1–5 in `ingested_at` order, CliTest_20261220 is 1.
- `mags.project_id` is gone. There was no ERROR or WARN in the log after the restart.

### P04 `db-migrate` by hand
- The two separate migrations and the live database have the same content (sha256 `5ca28934…`). No scratch config named a live path.
- `reconcile` on the scratch copies gave rc 1, for missing mag folders only. The scratch folders are deleted.

**P04.5 (20:47:58).** At Wium's request, steps 1–4 were run on serval's database in place of elever's, from two new copies (`mig-c`, `mig-d`) of the P00 backup (sha256 `75938698…`, checked first). The live database and the snapshot were not used.
- Each: schema 5 before, 9 after, `integrity_check` `ok`, `foreign_key_check` empty, `reconcile --all` rc 1 with missing mag folders only.
- Counts in both: 6 mags, 17 clips, 3 projects (ServalTest, CliTest_20261220, Unassigned), 8 encoder jobs, 6 active links.
- `mag_projects` of mig-c, mig-d and the live database (its first six mags) are identical, sha256 `5ca28934…`, as in P04.3.
- Both folders deleted. This repeats P04.1–4 on the same data, so it adds no check against a second data set.

### P05 Mag cards
- Run 1 at 18:45:00 rewrote all six cards (`format, projects`). Run 2 said `ok` for all six.
- Each backup is byte-identical to the old card. Manifest and logging are unchanged.
- A separate check of the C4 hashes against each ASC MHL was good for all six. `reconcile --all --verify-hashes`: all `ok`, rc 0.
- Example: `c3699b90-… | ServalTest | 3 | 2015_01_01_ServalTest_sony-pxw-fs5_Mag03`.

### P06 Names
- Logging, Encoder, Zmag manager, Library and Export bins name mags by display name. `mags show <name>` and `logging show <name>` work and print a `folder` line.
- A new ad-hoc job (`dd5937e5`) was made and cancelled in the TUI.
- **P06.2 FAIL:** the Encoder's details pane cuts off `MagNN` at both sizes. The job list loses the status at 120x36, and sometimes at 150x42.
- **P06.6 FAIL:** `magvault bins show <export>` lists clips by mag folder.

### P07 The client
- The VG20 card was staged with `/2`, an empty number and `2011_05_01_ServalTest_VG20_MagNew`.
- Sync 1 (18:49:20) committed it as number 6, with one 320p job queued. The client log at 18:49:36: `magcard now names it 2011_05_01_ServalTest_VG20_Mag06 (local staging; previous card backed up)`. It was not listed as `assigned`.
- The plan expects that rewrite in sync 2; it came at the end of sync 1. Syncs 2 and 3 rewrote nothing. The plan's text should be corrected.
- `assignments.cache` starts with `format: magvault-assignments/2` and has the mag's number 6.

### P08 A temp mag's 320p job
P7-Temp (from the client, `113b8bfe`) and P7-TempS (ingested on serval, `dfb66ee3`) each got one queued 320p job, with clips `pending`. The ingest on serval printed `proxy   320p job queued`, and its summary has the 320p line.

### P09 Merge
- The confirm popup says the mags move and their cards are rewritten, and names no jobs. 18:50:41: `P7-Temp (T) merged into ServalTest: 1 mag(s)`. The mag still had one 320p job and became ServalTest number 7.
- Client sync: `assigned  20261220_113b8bfe-…  now in project ServalTest  (local staging; card rewritten)`.
- The queue resumed at 18:50:48. All three 320p jobs finished on the GPU by 18:51:01, and their proxies are there.

### P10 The right pane
Order, names, shoot day and logged count are right. **P10.1 FAIL:** frame rates are raw fractions and run into the date, for example `25/1i/25/1/50/1 fps2015-01-01`. The plan expects `25/50 fps`. Unassigned and the empty project show `Mags (0)` and `(none)`. F1 explains the pane.

### P11 `z`
- Five jobs (1.3 GB) were queued at 18:51:42 and each was `copied to zmag-02 and verified`, the last at 18:52:46. The second `z` says `7 of 7 here` and `Nothing to send`.
- `zmags project ServalTest zmag-02` gives `error: nothing to send: …`, rc 1. `zmags project CliTest_20261220 zmag-02` sent its one mag, verified at 18:52:57.
- **P11.7:** 19:14:32 `Eject zmag-02 by magvault: zmag-02 ejected; its drives can be removed`. `z` then says `No zmag is mounted here. Plug one in and see it in the Zmag manager (z on the dashboard).` `zmags project ServalTest zmag-02` gives `error: zmag-02 is not a zmag mounted here`, rc 1.
- **P11.8:** 19:19:45 `zmag-02: imported`, after the checks (`magvault:type=zmag`, every dataset under its mount point) and with setuid, devices and exec off. The pool is ONLINE with no errors, all 8 copies are `complete`, and `z`'s line is `7 of 7 here` again. It is mounted, as at the start.
- **Both went through the popup with the password.** serval's sudo log has `magvault-helper zmag-export zmag-02` at 19:14:30 and `magvault-helper zmag-import` at 19:19:41. Until then the only rule for `magvault` was `/etc/sudoers.d/magvault-zmag`, which asks for a password every time. `/etc/sudoers.d/magvault-test` (`magvault ALL=(root) NOPASSWD: ALL`) was created at 19:19:42, after sudo had accepted the import. The tester did not create it.
- With that rule in place sudo no longer checks the password. The popup still appears (`open_zmag` asks unless it runs as root), but sudo accepts whatever is typed, so popup and wrong-password tests need the rule removed first.

### P12 The producer
There is no `z` in the key line, and pressing it does nothing. The pane is the same as the admin's. serve refused the command at 18:50:26: `zmag-copy by magvault-producer refused: zmags are the admin's …`.

### P13 Screen tour
146 text captures, all read. Two small `hevc-hq` jobs were made on this test's own mags to show a running and a waiting job (`2458ea38`, `01f1ef01`).

### P14 End state
- `integrity_check` `ok`, `foreign_key_check` empty, `status --check` rc 0.
- 9 mags, 23 clips, 5 projects and 14 encoder jobs. The six new jobs are three 320p, the cancelled `dd5937e5`, and the two `hevc-hq` jobs. `01f1ef01` finished at 18:59:51. `2458ea38` was slow and its capture was taken, so I cancelled it at 19:00:47.
- New mags: `042abf48` (ServalTest 6), `113b8bfe` (ServalTest 7, first P7-Temp 1) and `dfb66ee3` (P7-TempS 1). P7-Temp is closed; P7-TempS is open.
- zmag-02 has 8 complete copies: the 2 from before and 6 from P11. The queue is running, as in P01.
- magvault's log since the restart has no ERROR and 10 WARN lines: eight refused requests (slip 1, P12 and six `encoder new` tries, finding 7) and two expected frame-rate warnings for the VG20 card.
- Left in place: the test mags, as the plan says, their staged copies on the client, the `hevc-hq` output under `custom_encode/`, and the client key `claude-vm` (remove it with `magvault keys revoke claude-vm`).
- Changed on serval during the test, not by the tester: `/etc/sudoers.d/magvault-test`, still there at 19:21 (see P11).
- Removed: the P04 scratch folders, `/tmp/p7_server` on serval, the client's card mount and the tmux sessions.

## Screen review

| Capture | What is wrong | Finding |
|---|---|---|
| p06-encoder-*, encoder-running-waiting* | `MagNN` cut in the details pane; status cut in the list | 3, 4 |
| p10-servaltest | fractions; columns run together; camera cut to `son…7m3` | 5, 6 |
| p11-copies-done, zmag-forgotten-x-refused, sudo-import | two mags of different projects both show `2026_12_20…Mag01` | 8 |
| zmag-snaps | the mag is named by its folder id | 9 |
| p06-dash, dash-help | admin key line cut at both sizes; `F1` and quit are lost | 10 |
| p10-servaltest (120x36) | admin key line loses `F1` | 11 |
| dash-help | the Dashboard's help is titled "Project manager" | 12 |
| p11-sent | the batch status line is cut (`5 done … then a`) | 13 |
| zmag-help | says a new zmag takes four drives; the screen says 2 to 12 | 14 |
| projects-new-form-after-esc | typed text dropped without a question | 15 |
| p06-encoder-new-confirm, p06-logging-complete-question | wrapped lines lose their indent | 17 |
| p10-empty-project | the merged temp says "Approved … by magvault" | 17 |
| p10-*, p11-z-* (120x36) | the project list cuts `1 mag(s)` to `1 mag` | 17 |

The other captures show no defect. The colours in the two ANSI captures were not judged by eye.

## Findings

None is a risk to data.

1. **The same mag has two names after an upgrade.** serval's camera profiles date from 12 December and have no `short_name`, so serve uses the profile id. The newer client has short names. Mag `042abf48` is `…_VG20_Mag06` on its cards and `…_sony-vg20_Mag06` on serval's screens; `113b8bfe` is `…_A7III_Mag07` on the client's card and `…_sony-ilce-7m3_Mag07` on the server's. *Fix:* on upgrade, add the missing `short_name` to shipped profiles, or let serve alone make the name and send it to the client. Best settled before elever is upgraded.
2. **`bins show` lists clips by folder** (P06.6). *Fix:* in `show_lines` (`src/cli/bins.rs`) print `k.mag_name`, as the screen does, not `k.mag_folder`.
3. **The Encoder's details pane cuts off the mag number** (P06.2). *Fix:* `src/tui/server/encoder/view.rs:93` should use `cut_name`, not `cut`.
4. **The Encoder's list cuts off the status** (P06.2). At 120x36 done and cancelled look the same. *Fix:* fit the line at `view.rs:31` to the pane: shorten the name with `cut_name` and drop the project, which the name already has.
5. **Frame rates are raw fractions** (P10.1). *Fix:* format them at `src/tui/server/data.rs:94` as elsewhere (`25/50 fps`).
6. **The right pane's columns run together, and the camera is cut to 7 characters** (P10.1). *Fix:* cut the frame rate to its column and keep a space after it; give the camera more room, or use the short name.
7. **`encoder new` and `encoder clips` do not take a display name**, although `encoder` prints one: `refused by serve: no mag 2011_05_01_…_Mag06`. `reconcile` also takes only a UUID or folder. The help's examples use a short folder (`20261203_4bfb9afb`), which is refused too. *Fix:* use the same lookup as `mags show`, and correct the examples.
8. **Cut names can be identical.** In the Zmag manager's "all projects" list, two mags of different projects both show `2026_12_20…Mag01`. *Fix:* keep part of the project when the list covers more than one.
9. **Zmag snapshots names the mag by folder id.** *Fix:* use the display name in `src/tui/server/zmag/snaps.rs`.
10. **The Dashboard's key line is cut at both sizes** for the admin. *Fix:* shorten `dashboard_keys` (`src/tui/server/view.rs:106`); the modules are already listed above it.
11. **The Project manager's key line loses `F1` at 120x36** for the admin. *Fix:* a shorter line below 150 columns, as other screens have.
12. **The Dashboard's F1 help is titled "Project manager"** and describes it. *Fix:* give the Dashboard its own help, or a title that says why.
13. **The status line after `z` is cut, and misleads.** It starts `5 done` when the five copies are only queued. *Fix:* say `5 queued`, and shorten it.
14. **The Zmag manager's help says "new zmag (four raw drives)".** The screen takes 2 to 12. *Fix:* correct the help.
15. **Esc on the new project form drops typed text without a question.** `docs/screen-tour.md` lists a "discard changes?" popup. *Fix:* add the question, or correct the tour.
16. **Jobs made in the same second may run in either order.** The help says oldest first, but `created_at` has whole seconds and the tie is broken by a random UUID (`src/encoder/queue.rs:228`). `01f1ef01`, queued second, ran first. *Fix:* order by `rowid` after `created_at`.
17. **Small things.** A merged temp project shows "Approved … by magvault" in its details, though it was merged. The project list cuts `1 mag(s)` at 120x36. Wrapped confirm text loses its indent. `magvault projects` help gives `--all` for the server only, but the client takes it. The ingest summary names `default-320p` while serve uses `default-320p-gpu`.

Two things seen but not looked into: the Library's project list does not show Unassigned, and a copy's progress bar was at 0% when the pool already held 432 MB.

## sha256

| File | sha256 |
|---|---|
| `magvault` (installed, `/proc/735228/exe`, client) | `5e5848b4c5bb8ff50c0585ef859a541b187b95950de00fa63bec8f228cbb7701` |
| `magvault-helper` | `59448da8e279ccef7813605dc3610b0c865ee4513a9fe748bcce29411f8ae967` |
| old `magvault` (`caa16e6`) | `2755857d8598cff1dca1d47eac6095be5960425720cd59304c83acf93de684ce` |
| old `magvault-helper` | `0c7de05362e38ec7de4ecbf16881c2abc06a38360cf2111e8a7bf1278ebfa6f9` |
| database backup (P00) | `75938698917fb85809da6ea5c1a26cd87435fa0ee63703b43dbf6e164d4d7ecb` |

**Backup location:** `/home/magvault/backup-20261220-pre80f08bb/` and the snapshot `wildraid/magvault/db@pre-80f08bb`, both on serval.

**Secrets:** the report and all captures were searched for passwords, private keys and tokens; there are none. The `grep -F -f` search for the sudo password itself was not done, because the tester does not know it. No capture was taken while a popup held input, apart from the one stray dot of slip 2.
