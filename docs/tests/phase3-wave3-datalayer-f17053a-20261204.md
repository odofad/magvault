# Wave 3 data-layer retest at f17053a

- **Date:** 2026-12-04, about 09:36–10:05 SAST (UTC+2). Log lines are quoted in UTC (`Z`).
- **Tester:** Grok Bot (executor), for Wium (t246u). No code changes.
- **Server:** elever ("courage" in the brief; the old courage host is decommissioned). **Client:** rafiki.
- **Result: PASS, with two findings about the environment (not the code).**
  1. `path.conf` does not point at `/magvault/mags`. It points at `/srv/magvault/mags`, which is the ZFS dataset `wildraid/magvault/mags`. `/magvault` does not exist. I tested against the configured paths and left `path.conf` unchanged.
  2. `reconcile --all` exits 1 before any test step. `mags/` holds 14 folders with no database record. These are client commits from the 2026-11-28 retests (e.g. `20110501_c280a4e9…`, project `RETEST_NOSET`) that predate the current database; no database backup since 2026-12-02 has them. The orphan test therefore compares against this baseline of 14. Every mag that has a database record reconciles `ok`, and `reconcile <all 17 database mags> --verify-hashes` exits 0.

## Summary

| Step | Result |
|---|---|
| Setup: f17053a, build, install, rollback point, serve restart (both hosts) | PASS (source fetched with a bundle; elever cannot reach GitHub) |
| `path.conf` points at `/magvault/mags` and `/magvault/mags/.incoming` | **DIFFERS**: `/srv/magvault/mags`, `/srv/magvault/mags/.incoming` (finding 1) |
| Ingest, full path (folder, magcard.txt, database rows, proxy job, log line) | PASS |
| Source card hashes unchanged, card read-only | PASS (24/24 files and the image sha256 identical) |
| `reconcile --all`: exit 0, no integrity errors | **Baseline exit 1** (14 pre-existing orphans, finding 2). The database mags only: exit 0, 17/17 `ok` with `--verify-hashes` |
| Orphan folder reported, exit 1 | PASS (15th INTEGRITY line names the test folder) |
| Orphan removed, back to baseline | PASS (14 again; not exit 0 because of finding 2) |
| Project manager: create, close, reopen W3Test; database matches | PASS |
| Encoder queue: job recorded, queue lists it | PASS |
| Gate path from rafiki: server commits, client sees it | PASS |
| Logs: new failure-log lines only on real write failures | PASS: none occurred (0 lines), no unexpected WARN or ERROR |
| `cargo test` | PASS |
| `tests/run.sh full` as root (`e2e.sh`, `e2e-phase1.sh`, contract, compliance) | PASS |
| `tests/contract/run.sh` as magvault | PASS |

## Setup
- **Source:** `git fetch` on elever failed with `fatal: unable to access 'https://github.com/odofad/magvault.git/': Failed to connect to github.com port 443`. elever has no outbound HTTPS to GitHub right now; DNS works and the connection is refused.
  - Workaround: I cloned the public repository on the tester's box and made a git bundle of `6a4483a..main` (111852 bytes, sha256 `a97fc88f…`; source code only, no media).
  - I copied the bundle to elever, then ran `git fetch` from the bundle into `origin/main` and `git merge --ff-only` as magvault.
  - HEAD is `f17053aa960ce17de75eda3100c40fd647584fea`: 20 commits since 6a4483a, 38 files.
- **Backup:** `/home/magvault/backup-20261204-pref17053a/`. It holds:
  - the 6a4483a binaries, `config/`, `etc-magvault/`, `encoders/` and `magvault.sqlite`;
  - the id and usr-lib listings;
  - the logs of this run.
- **Snapshot:** `wildraid/magvault/db@pre-f17053a`.
- **Build:** `cargo build --release` finished in 25.19 s, no warnings.
- **sha256, identical on elever (build output and installed) and rafiki (copied host to host with scp):**
  - `magvault` `96faf9a3c6d3f330497ff86cd73bc8d3248fe21263f8aae39a45303dc645c0c9`
  - `magvault-helper` `87ea0f3702401669eac8b00ea8a3d3d66c00d3ccb108b6041d10efcd074931cd` (unchanged)
- **rafiki backup:** `~/mvclient-bin/old-20261204-pref17053a/` (6a4483a binaries, usr-lib helper, `config/`).
- **serve:** restarted at 07:39:00Z, now PID 4351:
```
2026-12-04T07:39:01Z  INFO   encoder   encoder: GPU · default-320p-gpu · /dev/dri/renderD128
2026-12-04T07:39:01Z  INFO   system    serve started (client commits)
```
- **path.conf** (unchanged):
```
mags: /srv/magvault/mags
incoming: /srv/magvault/mags/.incoming
proxies: /srv/magvault/proxies
db: /srv/magvault/db
logs: /srv/magvault/logs
```
  - `/srv/magvault` is `wildraid/magvault`, with child datasets `mags`, `db`, `proxies`, `logs` and others. `ls /magvault` gives `No such file or directory`.

## Ingest (full path): PASS
- **Source:** `/wildraid/camtest/images/Sony-PXW-FS5.img`, attached with `losetup -r -P` and mounted `ro` on `/mnt/mvt-w3-fs5` (exfat, `ro`). A write probe failed with `touch: … Read-only file system`.
- **Before:** image sha256 `6e81f60d5e184ef549da56136f1dfff7df3e121941539fb0844ec88d84fa764f`; a sha256 list of the 24 files was saved.
- **Command:** as magvault, `magvault ingest /mnt/mvt-w3-fs5 --project W3Test --yes` returned rc=0:
```
  project     W3Test [65caf1d4-b3ac-45d5-b745-0ef7f18b474c]
  WARNING     Camera footage does not meet project requirements. (frame rate mixed: 25 fps, 50 fps (project requires 25 fps)). Not a hard stop; logged to the project.
  proxy       320p job queued with profile default-320p
ingested 20150101_22b85bf3-0e37-490a-82b0-cdf39af85dbc
  folder  /srv/magvault/mags/20150101_22b85bf3-0e37-490a-82b0-cdf39af85dbc
  files   24 (4 clips) · 232.0 MB
```
- **Folder:** `AVF_INFO/`, `PRIVATE/`, `ascmhl/` and `magcard.txt` (3916 B), owned by magvault.
- **magcard.txt:** `format: magvault-magcard/1`, `mag_uuid: 22b85bf3-…`, `project_name: W3Test`, `project_kind: real`, `camera_profile_id: sony-pxw-fs5`, `ingested_by: magvault@elever`, `requirements_warning: frame rate mixed: 25 fps, 50 fps (project requires 25 fps)`, then the manifest.
- **Database:**
  - `mags`: `20150101_22b85bf3-…  W3Test  online  24  231990507  sony-pxw-fs5  magvault@elever  2026-12-04T07:41:18Z`.
  - 4 `clips` rows (MTS 50/1 1920x1080; MXF 25/1 3840x2160; 2 × MXF 50/1 1920x1080) and 24 `files` rows.
  - Job `5e20e1cf  320p  default-320p-gpu  created 07:41:18Z  4 clips`. Once the job finished, all 4 clips were `proxy_status ready`.
- **Log:**
```
2026-12-04T07:41:20Z  WARN   project   project W3Test: Camera footage does not meet project requirements. Mag 20150101_22b85bf3-…: frame rate mixed: 25 fps, 50 fps (project requires 25 fps)
2026-12-04T07:41:20Z  INFO   ingest    Mag 20150101_22b85bf3-0e37-490a-82b0-cdf39af85dbc ingested (232.0 MB) · 24 files, 4 clips · project W3Test
2026-12-04T07:41:20Z  INFO   encoder   320p proxy job queued for 20150101_22b85bf3-… (4 clips, profile default-320p)
2026-12-04T07:41:20Z  INFO   encoder   320p job 5e20e1cf for 20150101_22b85bf3-… started: 4 clip(s), GPU profile default-320p-gpu
2026-12-04T07:41:35Z  INFO   encoder   320p job 5e20e1cf for 20150101_22b85bf3-… done: 4 clip(s) on the GPU (default-320p-gpu) in 14 s
```
- **After:** `file hashes identical (24 files)`, and the image sha256 is unchanged (`6e81f60d…`). Unmounted, loop detached.

## Reconcile
- **Baseline** (after both test ingests), `magvault reconcile --all`: `[exit=1]`, `ok: 17  INTEGRITY: 14`. Every INTEGRITY line has the form:
```
INTEGRITY 20110501_c280a4e9-93ad-48b4-b153-0a3274f78c13  folder in mags/ has no database record (left as is: not adopted, not deleted)
```
  - Each comes with `ERROR system Folder in mags/ with no database record: <folder>`.
  - The 14 folders are `20110501_c280a4e9`, `20110501_fced4196`, `20150101_7ab7c686`, `20150101_c3a9cb36`, and `20261127_` `0a877f07`, `3473fd89`, `538191ff`, `72e890d7`, `9c74ac2b`, `9c787ee0`, `9ca1b720`, `afae6bdf`, `df1e49e0`, `f1c3e66a`.
  - All are from 2026-11-28 and were left in place. reconcile does not adopt or delete them.
- **Database mags only:** `magvault reconcile <the 17 database folders> --verify-hashes` → `[exit=0]  ok: 17 of 17`. There are no metadata, manifest or hash integrity errors.
- **Orphan:** as magvault, `mkdir /srv/magvault/mags/W3TEST-ORPHAN-delete-me` with a README:
```
[exit=1]   ok: 17  INTEGRITY: 15
INTEGRITY W3TEST-ORPHAN-delete-me  folder in mags/ has no database record (left as is: not adopted, not deleted)
2026-12-04T07:43:37Z  ERROR  system    Folder in mags/ with no database record: W3TEST-ORPHAN-delete-me
```
- **Removed** (`rm -rf`): `[exit=1]   ok: 17  INTEGRITY: 14`. This is back to the baseline, and the test folder is no longer reported.

## Project manager: PASS
```
$ magvault projects create W3Test --require-fps 25 --notes "Wave 3 data-layer retest (test project)"
real project W3Test created (requires 25 fps)
  project 65caf1d4-b3ac-45d5-b745-0ef7f18b474c
$ magvault projects close W3Test
W3Test closed (hidden from ingest)
$ magvault projects reopen W3Test
W3Test reopened
```

Database after each step (`name kind status requirements created_at updated_at seq approved_by`):

| After | Row |
|---|---|
| create | `W3Test real open fps=25 07:40:19Z 07:40:19Z 13 magvault` |
| close | `W3Test real closed fps=25 07:40:19Z 07:40:21Z 13 magvault` (and `projects --all` shows `· closed`) |
| reopen | `W3Test real open fps=25 07:40:19Z 07:40:23Z 13 magvault` |

- `project_log`: `Real project created by magvault (requires 25 fps)`, `Closed by magvault`, `Reopened by magvault`.
- Server log: `INFO project create by magvault: …`, `close by magvault: …`, `reopen by magvault: …`.

## Encoder queue: PASS
`magvault encoder status`:
```
encoder  GPU · default-320p-gpu · /dev/dri/renderD128
queue    running
5e20e1cf  320p   20150101_22b85bf3-0e37-490a-82b0-cdf39af85dbc  W3Test  default-320p-gpu  done     4/4 clip(s)  2026-12-04T07:41:35Z
```
- The database row reads `5e20e1cf 320p done default-320p-gpu created 2026-12-04T07:41:18Z finished 2026-12-04T07:41:35Z`.
- The gate job `140e5821` (below) is listed the same way.

## Gate path from rafiki: PASS
- **Source:** rafiki's `~/mvtest-20261202/images/Sony-ILCE-7M3.img`, mounted `loop,ro` (image sha256 `a1ce9156…`, 12 files hashed).
- RETEST1 was not involved: it was not mounted on rafiki this morning, and I left it as it was.
- **Command:** `magvault ingest /mnt/mvt-a7m3 --project W3Test --yes --force` returned rc=0. `--force` was needed because the card was ingested before.
```
  route       card → local staging /home/rafiki/mvclient/staging → server
  server      magvaultclient@elever.tail8fd396.ts.net (reachable)
copying with rsync → magvaultclient@elever.tail8fd396.ts.net:20261127_9dd6573b-751c-4014-a660-660d450d47b1/
ingested 20261127_9dd6573b-751c-4014-a660-660d450d47b1
  server  committed
2026-12-04T07:42:19Z  INFO   sync      Mag 20261127_9dd6573b-… committed on the server (magvaultclient@elever.tail8fd396.ts.net)
```
- **Server:**
```
2026-12-04T07:42:17Z  INFO   ingest    Mag 20261127_9dd6573b-751c-4014-a660-660d450d47b1 committed from client rafiki · 97.6 MB · 12 files, 1 clips · project W3Test
2026-12-04T07:42:20Z  INFO   encoder   320p job 140e5821 for 20261127_9dd6573b-… done: 1 clip(s) on the GPU (default-320p-gpu) in 2 s
```
  - Database: `20261127_9dd6573b-…  W3Test  online  12  97553017  rafiki@rafiki`.
  - The folder holds `magcard.txt` (`project_name: W3Test`, `ingested_by: rafiki@rafiki`).
  - `.incoming` holds only its control folders.
- **Client sees it:**
  - `magvault staging` shows `20261127_9dd6573b-…  on the server; kept in staging until a second backup exists (field set)`.
  - `magvault projects` lists `W3Test  requires 25 fps`.
- **After:** card file hashes identical (12 files), image sha256 unchanged. Unmounted.

## Logs
- WARN and ERROR lines in the server log since 07:38Z, apart from reconcile:
```
07:41:20Z  WARN   project   project W3Test: … frame rate mixed: 25 fps, 50 fps (project requires 25 fps)
07:42:13Z  WARN   client    rafiki  [07:42:10Z] re-ingest of an already dumped card (earlier mag 20261127_23212cf8-…): forced (--force, …)
07:42:13Z  WARN   client    rafiki  [07:42:11Z] project W3Test: … frame rate 50 fps (project requires 25 fps)
07:42:17Z  WARN   project   project W3Test: … frame rate 50 fps (project requires 25 fps)
```
  - All four are expected (the test cards do not match 25 fps, and `--force` was used).
- **reconcile:** 57 `ERROR system Folder in mags/ with no database record` lines, from four runs (14 + 14 + 15 + 14). These are expected.
- **No other ERROR lines.**
- **New failure-log lines** from f43edaf (`cannot write the answer to request …`, `cannot write the result of … for client …`): 0 in the 2026-12-03 and 2026-12-04 logs. No write failure happened, and none was logged.

## Full suite: PASS
- **`cargo test --offline`** as magvault, `[exit=0]`:
```
test result: ok. 149 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 4.44s
test result: ok. 0 passed; 0 failed; …
test result: ok. 6 passed; 0 failed; …
test result: ok. 0 passed; 0 failed; …
```
- **`tests/run.sh full`** as root (runs `cargo test`, `tests/e2e.sh`, the contract, compliance and `tests/e2e-phase1.sh`), 07:44:30–08:01:10Z, `[exit=0]`:
```
ALL E2E CHECKS PASSED
contract: observable behaviour unchanged
compliance: no count above the baseline (25 measures)
ALL PHASE 1 E2E CHECKS PASSED
ALL FULL CHECKS PASSED in 1000 s
```
- **Ownership:** 1686 root-owned paths under `target/` and `Cargo.lock` were chowned back to magvault (0 after).
- **`tests/contract/run.sh`** as magvault, `[exit=0]`: `contract: observable behaviour unchanged`.

## Pool state at the end
```
NAME                       USED  AVAIL  REFER  MOUNTPOINT
wildraid                  17.2G  3.39T  9.66G  /wildraid
wildraid/magvault         3.90G  3.39T   209K  /srv/magvault
wildraid/magvault/mags    3.86G  3.39T  3.39G  /srv/magvault/mags
wildraid/magvault/proxies 39.9M  3.39T  39.8M  /srv/magvault/proxies
wildraid/magvault/db      2.28M  3.39T   279K  /srv/magvault/db
df: /srv/magvault/mags 3.4T size, 3.4G used, 3.4T avail, 1%
```
- **Mags:** 31 mag folders on disk. That is 17 with database records, all in test projects (RealTest 8, W3Test 2, W2Fps 1, S2TuiReal 1, S2TuiApproved 1, S2RetestApproved 1, S2CliRenamed 1, S2CliApproved2 1, RetestTemp 1), plus the 14 orphans.
- **This run added:** 2 mags (W3Test: `20150101_22b85bf3-…`, `20261127_9dd6573b-…`) and project W3Test.
- **Before this run:** `mags` used 3.70G (3.22G refer) and 29 folders.
- **Cleanup:** the orphan test folder is gone. No test loops or mounts are left.

## End state
- **elever:**
  - serve `active` (PID 4351, `alive … idle`), start-up line `encoder: GPU · default-320p-gpu · /dev/dri/renderD128`.
  - `magvault.conf` and `path.conf` are identical to the backup.
  - The checkout has no root-owned files; only earlier untracked reports remain.
- **rafiki:** the f17053a binaries are installed, no test image is mounted, and RETEST1 is untouched (not mounted, as found).
- **Test data left in place:** project W3Test with its 2 mags and proxies; the rafiki staging copy of `20261127_9dd6573b-…`.
