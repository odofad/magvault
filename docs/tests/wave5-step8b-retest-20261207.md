# Wave 5 Steps 7, 8, 8b: hardware retest, 2026-12-07

This retest covers the `client/` and `ingest/` splits, typed Settings and the `Ui` interface.

- **Commit:** `17225e0349e4e87bf450a2bde6aa39e892659047` (`17225e0`, test(ui): record what the ingest pipelines tell and ask the operator). `git pull --ff-only` on elever said "Already up to date"; GitHub `main` is the same sha.
- **Hosts:**
  - elever is the server. `magvault-serve` runs there, wildraid is mounted at `/srv/magvault`, and `path.conf` points `mags` at `/srv/magvault/mags`.
  - rafiki is the client. It is now a ThinkPad E15 running the same Ubuntu install, at LAN 192.168.10.92.
- **Window:** 2026-12-07 17:51 to 18:20 UTC (19:51 to 20:20 SAST).
- **Old binary used for the parity checks:** `f17053a`, the last build before Wave 5. It comes from `backup-20261204-pre17225e0/magvault.f17053a` on elever and `~/mvclient-bin/old-20261204-pre17225e0/magvault.f17053a` on rafiki.

**Result: all 7 items PASS.** `cargo test`, `tests/e2e.sh`, `tests/e2e-phase1.sh` (as root) and compliance are all green. The behaviour recording (`tests/contract/run.sh`) fails on one line. That failure comes from the test harness's date handling, not from Magvault behaviour; see *Anomalies*.

**No behaviour change.** Pure moves and splits, typed Settings and the Ui interface should have changed no behaviour, and none was seen:
- Every confirm prompt and summary compared byte for byte against `f17053a` was identical.
- The CLI result lines and the TUI job pane lines match `f17053a`, the earlier reports and the golden transcript, apart from data-dependent text such as UUIDs and copy counts.

## Deploy and rollback

The build was already current. `cargo build --release` finished in 0.96 s without compiling anything; `17225e0` had been built and installed on Dec 4 18:37 UTC. It was reinstalled the usual way and copied host to host to rafiki.

| Binary | sha256 | Where it was checked |
|---|---|---|
| `magvault` | `7dcff82c8c43ecb2ff51c1fc7e96b9e16a1868f0f4f88f019971c13fc7bf4d10` | elever `target/release` and `/usr/local/bin`; rafiki `~/mvclient-bin` |
| `magvault-helper` | `87ea0f3702401669eac8b00ea8a3d3d66c00d3ccb108b6041d10efcd074931cd` | elever `target/release` and `/usr/lib/magvault`; rafiki `~/mvclient-bin` and `/usr/lib/magvault` |

**Rollback points**
- **elever:** `/home/magvault/backup-20261207-pre17225e0/` holds the installed binaries, `config/`, `etc-magvault/`, `encoders/`, `magvault.sqlite` and `zpool.cache`.
  - The DB copy came from `.backup`. `integrity_check` returned `ok`, with 22 mags.
  - The snapshot is `wildraid/magvault/db@pre-17225e0-20261207`. `@pre-17225e0` already existed from Dec 4, so the date was added to the name.
  - The older `backup-20261204-pre17225e0/` was kept.
- **rafiki:** `~/mvclient-bin/old-20261207-pre17225e0/` holds the binaries, the `/usr/lib/magvault` helper and `mvclient-config`.

**serve after the restart:** `active`, MainPID 4644, NRestarts=0.
```
2026-12-07T17:53:00Z  INFO   encoder   encoder: GPU · default-320p-gpu · /dev/dri/renderD128
2026-12-07T17:53:00Z  INFO   system    serve started (client commits)
```

## Pool import incident (Dec 4): resolved
On Dec 4, elever booted without wildraid:
- `zfs-import-cache.service` logged `cannot import 'wildraid': no such pool or dataset`. The four wildraid disks (on the mpt2sas HBA) attached about two minutes after the import ran.
- `/srv/magvault` was an empty directory on the root fs.
- `magvault-serve` was in a restart loop: `cannot create /srv/magvault/mags: Permission denied`, NRestarts > 3000.

wildraid was then imported by name (never `-a`; zmag was not touched), and `cachefile=/etc/zfs/zpool.cache` was set. On Dec 5 elever rebooted several times, and serve started on the GPU each time. serve stopped at 17:20Z on Dec 5, and elever was offline until Dec 7.

Check today (uptime 7 min at 17:51 UTC):
- `wildraid` is ONLINE and imported at boot by `zfs-import-cache.service` ("Finished … Import ZFS pools by cache file" at 17:44:53Z).
- `/srv/magvault` is mounted from `wildraid/magvault`.
- `/etc/zfs/zpool.cache` lists only `wildraid`; zmag is not in it.
- Service state: `zfs-import-cache` enabled, `zfs-import-scan` disabled, `zfs-mount` enabled, `zfs.target` enabled, `zfs-import.target` enabled.
- serve started on the GPU at boot with NRestarts=0.
- **zmag is not imported.** `zpool list` shows only wildraid.

Nothing was changed.

## Item 1. Server ingest (card → mags/, magcard, MHL, DB): PASS
- **Source:** `/wildraid/camtest/images/Sony-PXW-FS5.img`, attached with `losetup -r -P` and mounted read-only (exfat `ro`).
- **Image sha256:** `6e81f60d…764f`, the same before and after. The sha256 list of all 24 files was also identical before and after.
- **Prompt parity:** run as magvault, answered `n`, old `f17053a` against new. The diff was **IDENTICAL**.
- **Answered `y`:**
```
Pull (verified copy) with these values? [y/N] y
hashing   232.0 MB / 232.0 MB  (100%)
copying with rsync → /srv/magvault/mags/.incoming/20150101_41909c85-bcdb-441b-b051-6aabc2794013/
verifying  232.0 MB / 232.0 MB  (100%)
WARNING: Camera footage does not meet project requirements. frame rate mixed: 25 fps, 50 fps (project requires 25 fps); logged to project W3Test
ingested 20150101_41909c85-bcdb-441b-b051-6aabc2794013
  folder  /srv/magvault/mags/20150101_41909c85-bcdb-441b-b051-6aabc2794013
  files   24 (4 clips) · 232.0 MB
  proxy   320p job queued
```
  The result block has the same shape as the golden transcript's "server ingest" block.
- **Folder:** `AVF_INFO/`, `PRIVATE/`, `ascmhl/` and `magcard.txt` (3916 B, `format: magvault-magcard/1`, `project_name: W3Test`, `camera_profile_id: sony-pxw-fs5`, `ingested_by: magvault@elever`, `requirements_warning: …`, followed by the manifest).
- **MHL:** `ascmhl/0001_20150101_41909c85-…_2026-12-07_175523Z.mhl` has 24 hash entries (c4).
- **DB:** mag `online`, 24 files, 231990507 bytes, `sony-pxw-fs5`, `magvault@elever`. There are 4 clip rows (50/1 and 25/1, 1920x1080 and 3840x2160) and 24 file rows.
- **Copy check:** the destination content hashes match the source hashes (24 of 24).
- **Log and encoder:**
```
INFO   ingest    Mag 20150101_41909c85-… ingested (232.0 MB) · 24 files, 4 clips · project W3Test
INFO   encoder   320p proxy job queued for 20150101_41909c85-… (4 clips, profile default-320p)
INFO   encoder   320p job dcf209db for 20150101_41909c85-… done: 4 clip(s) on the GPU (default-320p-gpu) in 25 s
```

## Item 2. Client ingest through staging (card → local staging → SSH gate → serve → commit): PASS
- **Source:** the Sony a7 III test image on rafiki, mounted `loop,ro`. The image sha256 and the 12-file hash list were unchanged afterwards.
- **Prompt parity:** `ingest … --project W3Test --force` answered `n`, old against new. The diff was **IDENTICAL**, including the route, server, backup and staging lines and the `WARNING: already dumped …` line.
- **Answered `y`** (`--force` because the card had already been dumped):
```
verifying local copy  97.6 MB / 97.6 MB  (100%)
copying with rsync → magvaultclient@elever.tail8fd396.ts.net:20261127_40b2f4c5-abb5-4499-b6bc-0cc63c45f6ae/
local staging copy kept: on the server; kept in staging until a second backup exists (field set)
ingested 20261127_40b2f4c5-abb5-4499-b6bc-0cc63c45f6ae
  route   card → local staging /home/rafiki/mvclient/staging → server
  server  committed
  staging kept
```
- **Client log:** `INFO sync Mag 20261127_40b2f4c5-… committed on the server (magvaultclient@elever.tail8fd396.ts.net)`
- **Server log:**
  - `INFO ingest Mag 20261127_40b2f4c5-… committed from client rafiki · 97.6 MB · 12 files, 1 clips · project W3Test`
  - Job `3092b14a` `done: 1 clip(s) on the GPU (default-320p-gpu) in 2 s`.
  - DB row `online`, 12 files, `rafiki@rafiki`. The folder has `magcard.txt` and an `ascmhl/` chain. `.incoming` holds only its control directories.

## Item 3. Client ingest through a field set (`--via set`): PASS
RETEST1 was plugged into rafiki. It started `valid · 0 mag(s)` and was mounted for the test.
- **Prompt parity:** `ingest … --project W3Test --via set --set RETEST1 --no-sync --force` answered `n`, old against new. The diff was **IDENTICAL**:
```
  route       card → field set (master, then slave) → server
  field set   USB set RETEST1  ·  master + slave  ·  320.1 GB  ·  valid  ·  0 mag(s): 0 pending, 0 synced
  server      magvaultclient@elever.tail8fd396.ts.net (not contacted: --no-sync; mag stays pending)
```
- **Answered `y`:** a copy to RETEST1_M, verify, a copy to RETEST1_S, verify, then:
```
ingested 20261127_6e57617d-9304-4b68-be45-42c00fe3fa91
  route   card → field set (master, then slave) → server
  server  pending (run `magvault sync`)
```
- **Client log:** `INFO fieldset Mag 20261127_6e57617d-… copied to field set RETEST1 master and slave (pending)`
- **Drives:** the mag is on both drives and listed as `pending` in both `magvault-backup.txt` files. There is **no `.incoming`** on either drive.

## Item 4. Sync and its commit: PASS
- **Command:** `magvault sync --set RETEST1` returned rc=0:
```
sync 20261127_6e57617d-9304-4b68-be45-42c00fe3fa91 (field set RETEST1) …
synced    20261127_6e57617d-9304-4b68-be45-42c00fe3fa91  (field set RETEST1)
1 synced, 0 failed
```
  The output was preceded by 17 `kept … (local staging: on the server; kept in staging until a second backup exists (field set))` lines.
- **Comparison with the Dec 4 run (normalised):** the only difference is one more `kept` line, for today's item 2 mag.
- **Client:** `INFO sync Mag 20261127_6e57617d-… committed on the server; marked synced on field set RETEST1`. Both drives show `synced`.
- **Server:**
  - `INFO ingest Mag 20261127_6e57617d-… committed from client rafiki · 97.6 MB · 12 files, 1 clips · project W3Test`
  - Job `c055f409` done on the GPU. The DB row is `online`.

## Item 5. Prepare and Clean on a field set: PASS
**Clean on RETEST1** (1 synced mag):
- **CLI** `usb clean --set RETEST1` answered `n`, old against new. The diff was **IDENTICAL**:
```
Clean field backup set · RETEST1
  All mags on RETEST1 are on the server. Wipe master and slave?
  Deletes the 1 mag folder(s) on both drives.
  Keeps the set: magvault-backup.txt, set id, size limit and the master / slave roles. No re-prepare.
  After clean the set is empty, still valid, ready for new mags. This action is logged.
  Nothing is deleted until the sudo password is accepted.
  Wipe master and slave? [y/N] n
error: cancelled; nothing was deleted
```
- **TUI Clean** (Ingest → set → `c` → Enter → sudo password, using the Python terminal driver and a 0600 password file that was then shredded):
  - The popup text matches the Dec 4 run and the `6a4483a` run. Only the rows behind the popup and where the dump was cut differ.
  - Password prompt: `Clean RETEST1 needs your sudo password.` … `The password goes to sudo only; it is never logged.`
  - Job pane:
```
cleaned   RETEST1  (1 mag(s) removed; set still valid and empty)
done            Clean RETEST1: RETEST1 cleaned; set still valid and empty
```
  - Client log: `INFO fieldset Field set RETEST1 cleaned: 1 mag(s) removed from master and slave (removed 2)`.
  - Set status: `USB set RETEST1 · … · valid · 0 mag(s)`, with no `.incoming`.

**Prepare on loop devices** (64 MB master and 96 MB slave images; `/etc/magvault/allow-loop-devices` was created for the test and removed afterwards):
- **Prompt parity:** `usb prepare-master --device /dev/loop27 --label W5LOOP` answered `n`, old against new. The diff was **IDENTICAL**:
```
  Master  /dev/loop27 · 67.1 MB
  Set size 67.1 MB
  ALL DATA ON /dev/loop27 WILL BE DESTROYED. Then: format ext4, write magvault-backup.txt (master).
  Nothing is written until the sudo password is accepted.
  Confirm size and prepare the master? [y/N] n
error: cancelled; nothing was written
```
- **Answered `y`, then the sudo password:**
  - `master ready: W5LOOP at /media/rafiki/W5LOOP_M (set size 67.1 MB)`
  - `slave ready: set W5LOOP is complete (master + slave, 67.1 MB)`
  - Set status: `USB set W5LOOP · master + slave · 67.1 MB · valid · 0 mag(s)`.
  - Both `magvault-backup.txt` files show `role`, `set_id` (`fd3d6742-…`), `set_size: 67108864` and `label: W5LOOP`.
- **Clean on the empty W5LOOP set:** `usb clean --set W5LOOP` gave `error: W5LOOP holds no mags; nothing to clean`, rc=1 for both old and new (**IDENTICAL**).

## Item 6. A merge that rewrites cards (test projects only): PASS
The two temp projects W7Temp and W7TempB came from the TUI ingests in item 7; each holds one mag.
```
$ magvault projects merge W7Temp --into W3Test
W7Temp (T) merged into W3Test: 1 mag(s), 1 320p job(s) queued; 1 mag(s) do not meet its requirements (project log)
$ magvault projects merge W7TempB --into W3Test
W7TempB (T) merged into W3Test: 1 mag(s), 1 320p job(s) queued; 1 mag(s) do not meet its requirements (project log)
```
- **Cards rewritten:**
  - Each `magcard.txt` changed hash.
  - `.magvault/magcard.<stamp>.backup` was written for each.
  - Diff of the backup against the new card: `project_uuid` and `project_name` changed (W7TempB to W3Test), `project_kind` changed from temp to real, `updated_at` changed, and `project_requirements: fps=25` was dropped.
- **DB:** both mags are now under W3Test (real, online). W7Temp and W7TempB are `closed`.
- **Jobs:** `d71dd634` and `519b20bf` done on the GPU (`default-320p-gpu`).
- **Log:** `INFO project merge by magvault: W7Temp (T) merged into W3Test: …`
- **Hashes:** `magvault reconcile <both mags> --verify-hashes` gave `ok` for both, exit 0.

## Item 7. Ui interface behaviour (CLI and TUI job pane): PASS (no change)
- **CLI confirm prompts and summaries:** byte-identical, old `f17053a` against new `17225e0`, for:
  - server ingest
  - client staging ingest
  - client `--via set` ingest
  - `usb clean` on a set with mags
  - `usb clean` on an empty set
  - `usb prepare-master`
- **CLI progress lines:** the forms are the same as before: `hashing`, `verifying`, `verifying local copy`, then the rsync lines.
- **CLI result lines:** match the golden transcript and the `f17053a` report (`docs/tests/phase3-wave3-datalayer-f17053a-20261204.md`).
- **TUI job pane:** the same TUI ingest was driven with each binary: probe, new temp project (25 fps), Targets set to local staging only, `p`, the "Already dumped" popup, Enter. The new binary created W7Temp and the old one W7TempB.
  - Both job panes have 14 lines.
  - After normalising, old and new differ in one line only: `… (on server · 1 copy only)` against `… (2 copies · on server)`. That text describes the earlier mag, which was different for each run, so it is data, not behaviour. The "Already dumped" popup differs the same way and nothing else changed.
  - Compared with the Dec 4 new-binary run, the only difference is that same copy-count text.
- **TUI Clean:** the popup, password prompt and job pane result lines are unchanged (see item 5).

## Suites
| Suite | Result |
|---|---|
| `cargo test --offline` (magvault) | exit 0. 236 + 6 + 8 + 4 + 4 + 6 + 13 tests passed, 0 failed |
| `tests/run.sh full` (root) | rustfmt ok; clippy ok; unit tests ok; **Phase 0 e2e (`tests/e2e.sh`): `ALL E2E CHECKS PASSED`**; behaviour recording: FAIL, date harness only (see *Anomalies*). `set -e` stopped the script there, so the last two steps were run separately below |
| `tests/compliance.sh` (root) | `compliance: no count above the baseline (25 measures)`, exit 0 |
| `tests/e2e-phase1.sh` (root, loop-device sections included) | `ALL PHASE 1 E2E CHECKS PASSED`, exit 0 |
| `tests/contract/run.sh` (magvault) | `contract: FAIL observable behaviour changed …`, exit 1. Same single line as above |

## Anomalies
1. **The behaviour recording fails because of the date.**
   - **The failing line:** the only difference is in the `encoder new` help example:
```
-  magvault encoder new <TODAYC>_4bfb9afb --profile hevc-hq --file A001/C001.MP4
+  magvault encoder new 20261203_4bfb9afb --profile hevc-hq --file A001/C001.MP4
```
   - **Cause:** `src/cli/help.rs:385` has the literal `20261203_4bfb9afb`. `tests/contract/normalize.py` replaces only today's and yesterday's dates with `<TODAYC>`. The golden copy was recorded on 2026-12-03, so the run passed on Dec 3 and 4 (Dec 4 passed with this same build) and fails from Dec 5 on.
   - **Proof that nothing else changed:** with that date set back to `<TODAYC>`, today's `transcript.txt` is identical to the golden copy. `files.txt`, `logs.txt` and `schema.txt` match as well.
   - **This is not a behaviour change.** It does need a fix in the help example or the normaliser. Nothing was changed here (no code changes).
2. **`reconcile --all` exits 1** only because of the 14 known orphan mag folders (`folder in mags/ has no database record (left as is: not adopted, not deleted)`). They were left untouched as asked; no other INTEGRITY line appeared.
3. **The server ingest summary says `proxy 320p job queued with profile default-320p`** while the job ran with `default-320p-gpu`. This is unchanged from `f17053a` (identical prompt diff), so it is noted only.
4. **Pre-existing cosmetic text in the TUI job pane, the same in old and new:** `route card → local staging staging → server` and `already dumped … as mag mag 2026-11-27`.
5. **WARN lines in the test window (server):** only the expected frame-rate requirement warnings (W3Test requires 25 fps; the cards are 50 fps or mixed) and the forced re-ingest warnings relayed from the client. No ERROR lines appeared, and there were no failure-log (`cannot write`) lines.

## State after the test
- **serve:** `active`, MainPID 4644, NRestarts=0, on the GPU.
- **RETEST1:** `valid · 0 mag(s)`, no `.incoming`. It was unmounted again, as it was found.
- **Test mags created today:** 5, all in W3Test:
  - `20150101_41909c85` (server)
  - `20261127_40b2f4c5` (staging)
  - `20261127_6e57617d` (field set)
  - `20261127_f0ec99a3` and `20261127_92a7fe65` (merged from W7Temp and W7TempB)
- **Test projects:** W3Test (real, open, 12 mags), and W5Temp, W5TempB, W7Temp and W7TempB (temp, closed, 0 mags).
- **Mag count:** 27 mags in the DB and 41 folders in `mags/` (14 orphans, untouched).
- **Secrets:** a leak check on rafiki (`grep -c -F -f` with a 0600 file that was then shredded) found 0 hits in `auth.log`, today's journal, the client logs and the work files.
- **Pool `wildraid`:**

| | Before | After |
|---|---|---|
| `zpool list` alloc / free | 36.0G / 7.23T | 36.5G / 7.23T |
| `wildraid/magvault/mags` used | 4.09G | 4.32G |
| wildraid avail | 3.39T | 3.39T |

  The pool is `healthy`. zmag is still not imported.
- **Cleaned up:**
  - Loop mounts and loop devices on elever (FS5) and rafiki (a7 III, W5LOOP master and slave).
  - The W5LOOP image files and mount points.
  - `/etc/magvault/allow-loop-devices` on rafiki.
  - `/tmp/mv17225e0` on elever.
  - The e2e scratch directories `target/e2e-work` (3.1 GB) and `target/e2e1-work` (39 MB). `/` on elever went from 22G to 19G used.
  - `target/` was chowned back to magvault; there are no files in it owned by anyone else.
  - rafiki's local staging (3.1 GB of test mags kept until a second backup exists) was left as is.
