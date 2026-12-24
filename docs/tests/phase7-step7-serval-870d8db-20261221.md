# Phase 7 step 7 at `870d8db` on **serval**, 2026-12-21

- **Status:** **STOPPED at a blocking FAIL in S04.1.** After serve writes `config/locations.txt` and `config/people.txt`, `magvault-producer` cannot read them. Every later list command by a producer fails. S00–S03 PASS. S04.2 onward was not run. S07 (the wipe) was not run, so serval's test data is untouched.
- **Machines:** server serval; client claude_vm.
- **Date:** 2026-12-21, 12:26–12:34 UTC (14:26–14:34 SAST). All times below are UTC.
- **Tester:** Claude on claude_vm. Every step was run and checked directly; there was no LLM runner.
- **Commit:** `870d8dbc31fc917b7053b049b6744f2035723b31` (head of `main`). Before: `ec03615`, schema 9.
- **Plan:** `docs/tests/plans/phase7-step7-serval-20261221.md`.
- **Evidence:** `docs/tests/assets/phase7-step7-serval-870d8db-20261221/s04-cli-output.txt`. No TUI step was reached, so there are no screen captures.
- **Backup:** `/home/magvault/backup-20261221-pre870d8db/` on serval and the snapshot `wildraid/magvault/db@pre-870d8db` (12:26).

## Rules kept, and the slips

- Not touched: wildraid's drives (apart from S00's snapshot and normal magvault data), the old pool zmag, the OS disks, orphan mag folders, sshd, `~magvaultclient/.ssh/authorized_keys`, WireGuard, `/etc/multipath.conf`, sdm, sdo, Z1Z91EMK, elever, dora and the production hosts.
- No `zfs destroy`, `rollback` or `receive -F`. zmag-02 was not used.
- `/etc/sudoers.d/` was recorded and not changed.
- No code, `path.conf` or `magvault.conf` was changed. No file mode was changed to get around the FAIL.
- No card image was opened. No password was typed, and no sudo popup appeared.
- **Slip 1.** The stop-state script ran `zpool list -H -o name,health` (12:33:37). The plan's Out of bounds says "No `zpool` commands". The command only reads (wildraid and zmag-02 ONLINE) and changed nothing.
- **Backup beyond the plan.** S00 says the database needs no backup. §10 asks for the `sqlite3 .backup` and the `db@pre-<commit>` snapshot, so both were made. They are only extra copies.

## Result

| Step | Result |
|---|---|
| S00 Backup | **PASS** |
| S01 Start state | **Done** |
| S02 Build, install, schema 10 | **PASS** (finding 2) |
| S03 Reconcile adds the card keys once | **PASS** |
| S04 The lists on the command line | **FAIL (blocking)** in S04.1 (finding 1). The first add of each list worked; every later command failed |
| S05–S14 | **not run** (stopped) |

## Evidence

### S00 Backup (12:26)
- `/home/magvault/backup-20261221-pre870d8db/` holds `magvault` and `magvault-helper` (both at `ec03615`), `config/`, `etc-magvault/`, and the serve unit with its override.
- It also holds `magvault.sqlite` made with sqlite3 `.backup`: integrity `ok`, schema 9, sha256 `5df6e889ea39e6df7c6a27a78a5e99e452bc421366c54a79c38e28c467cee7f3`.
- Snapshot `wildraid/magvault/db@pre-870d8db`.

### S01 Start state (12:26)
- `magvault 0.1.0 (ec03615)`, schema 9. The database held 11 mags, 26 clips, 5 projects and 18 jobs. The queue was running and the encoder is GPU.
- `magvault mags`:
  - nine `ServalTest` mags (`…_A7III_Mag01`, `FX6_Mag02`, `FS5_Mag03`–`05`, `VG20_Mag06`, `A7III_Mag07`, `FX6_Mag08`, `FS7_Mag09`);
  - `2026_12_20_P7-TempS_A7III_Mag01`;
  - `2026_12_20_CliTest_20261220_A7SIII_Mag01`.
- The cards of `042abf48` and `3687d233` are `magvault-magcard/2`. Their `# projects` lines are `c3699b90-… | ServalTest | 6 | 2011_05_01_ServalTest_VG20_Mag06` and `… | 3 | 2015_01_01_ServalTest_FS5_Mag03`.
- `/etc/sudoers.d/`: `README`, `llm_runner`, `llm_runner_reset`, `llm_runner_setup`, `magvault-test` (`magvault ALL=(root) NOPASSWD: ALL`, 2026-12-20 19:19:42), `magvault-zmag`, `serval-test-nopasswd`, `zfs`.
- Data: `mags` 1.5 GB, `proxies` 5.2 MB, `bins` 42 KB, `db` 114 KB. root_golden at 15.00%.

### S02 Build, install, schema 10
- **S02.1:** built on serval from 12:26:37 to 12:32:08 (5 min 30 s), rc 0, no warnings. Installed at 12:32:19 with modes `0755 root:root` as before, and serve restarted (pid 1048646).
  - `magvault` sha256 `acc0f03a…25a753e`: the same in the build, `/usr/local/bin`, `/proc/1048646/exe` and the client.
  - `magvault-helper` sha256 `f3958def…4808e3`.
  - `magvault 0.1.0 (870d8db)`; `status --check` gave `ok`.
- **S02.2:** `schema_version` 10. `PRAGMA foreign_key_check` printed nothing.
- **S02.3:** the plan's `primary_project_id` query gives 0. All 11 mags have `primary_project_id` set; `location`, `kind` and `camera_operator` are empty for all.
  - `113b8bfe` gets ServalTest: it was made in P7-Temp, which was merged and is no longer live.
- **S02.4:** serve published `.results/locations.txt` (`format: magvault-locations/1`, `# name | state | added_at | added_by`) and `.results/people.txt` (`format: magvault-people/1`, `# id | name | added_at | added_by`), each with only those two lines.
- The ten camera profiles are byte-identical to the backup, with the same owner and time.
- No log line records the move from schema 9 to 10 (finding 2).

### S03 Reconcile adds the card keys once (12:32:49)
- **S03.1:** run 1 rewrote all 11 cards (`database wins: primary_project`), each with `.magvault/magcard.20261221-123249.backup`.
  - The diff of `042abf48` against its backup adds only `location: `, `kind: `, `camera_operator: ` and `primary_project: c3699b90-…` after `gamut:`, and changes `updated_at`.
  - Every card has each key once. `primary_project` is ServalTest's UUID for nine mags, P7-TempS's for `dfb66ee3` and CliTest_20261220's for `e7b51eda`, the same as the database.
- **S03.2:** run 2 gave all 11 `ok`, nothing rewritten.

### S04 The lists on the command line (12:32:59), as `magvault-producer`
```
$ magvault locations add Maasai Mara
location Maasai-Mara added                                   rc=0
$ magvault locations add Ngorongoro-Crater
error: cannot read /home/magvault/config/locations.txt: Permission denied (os error 13)   rc=1
$ magvault people add Anna Kirui
person Anna Kirui added                                      rc=0
$ magvault people add John Smith
error: cannot read /home/magvault/config/people.txt: Permission denied (os error 13)      rc=1
```
- Every other S04.1–S04.5 command failed the same way, including the refusals and the plain `magvault locations` and `magvault people`. Full output: `s04-cli-output.txt`.
- serve's log has the two changes:
  ```
  2026-12-21T12:32:59Z  INFO   lists     location-add by magvault-producer: location Maasai-Mara added
  2026-12-21T12:33:00Z  INFO   lists     person-add by magvault-producer: person Anna Kirui added
  ```
- The files serve wrote:
  ```
  -rw-r-----   1 magvault magvault           130 Dec 21 12:32 locations.txt
  -rw-r--r--+  1 magvault magvault-producer  518 Dec 12 23:58 magvault.conf
  -rw-r-----   1 magvault magvault           153 Dec 21 12:33 people.txt
  ```
- `magvault-producer` is only in group `magvault-producer`. `/home/magvault/config` has group `magvault-producer` and an ACL but no setgid or default ACL. serve runs with `Group=magvault`.
- The first add of each list worked because the file did not exist yet. The producer's CLI reads the file itself before it sends a request.

### State at the stop (12:33:37)
- Build `870d8db`, schema 10. The database holds 11 mags. The queue is running with nothing queued.
- The lists hold `Maasai-Mara` (in use) and `Anna Kirui` (`803dc70e-3676-468a-9109-8fbc2570bd49`), both added by `magvault-producer`.
- serve is active. `/etc/sudoers.d/` is as in S01, and zmag-02's WWNs are present.
- The 11 old mags, proxies and exports are still there. S07 was not run.

## Findings

1. **Producers cannot read the lists serve writes (blocking).**
   - serve writes `config/locations.txt` and `config/people.txt` through `atomic_write_mode(…, SHARED_FILE)` (`src/lists.rs:203`, `src/lists/people.rs:176`): mode `0640`, group `magvault` (serve's `Group=`).
   - The config folder is not setgid, so the files do not get `magvault-producer`, unlike every other file there.
   - The producer's CLI reads the file before sending (`cannot read …: Permission denied`). So after the first change, a producer can neither change nor list either list. The server TUI's `l` popup for a producer is expected to fail the same way (not run).
   - *Fix, either of:*
     - write the two files with the config folder's group (`magvault-producer`, chown after the write, as `keep_owner_and_mode` does for profiles in `src/profile_edit.rs:396`) and mode `0640`, and have install make the folder setgid;
     - or have the producer's commands check against the published `.results` copy and leave the checks to serve.
   - Add a test that writes the lists as serve and reads them as another account in the producer group.
2. **The move to schema 10 is not logged.** The daily log has no line for it: `serve stopped`, then `serve started`. *Fix:* log `database upgraded: schema 9 → 10` (INFO `system`) where the migration runs, as other upgrades are recorded.

## sha256

| File | sha256 |
|---|---|
| `magvault` at `870d8db` (installed, `/proc/1048646/exe`, client) | `acc0f03ab8e4f4c8af7eec7b812360ed88fb1546d0c32791eb263864725a753e` |
| `magvault-helper` at `870d8db` | `f3958def4a25bfe878690313a7d608e5674d25c17885468cfaa2b45d1f4808e3` |
| `magvault` before (`ec03615`, in the backup) | `36e34f853073de13568dda21c9a74b7440d1fd3096cf31ff083948908893a6e3` |
| `magvault-helper` before | `59448da8e279ccef7813605dc3610b0c865ee4513a9fe748bcce29411f8ae967` |
| `magvault.sqlite` backup (S00) | `5df6e889ea39e6df7c6a27a78a5e99e452bc421366c54a79c38e28c467cee7f3` |

## Secret search

No password was used in this run, so there is no password file to `grep -F -f` against. The report and `s04-cli-output.txt` were searched for `password`, `passwd`, `secret`, `token`, `PRIVATE KEY`, `ssh-ed25519`, `ssh-rsa`, `BEGIN ` and long base64 runs. The only hits are this section's own words.
