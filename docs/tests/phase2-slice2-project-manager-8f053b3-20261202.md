# Slice 2 (Project manager) test of 8f053b3 on elever (server) + rafiki (client) — 2 Dec 2026

Tested 20:57–21:26 SAST (UTC+2). Log lines below are in UTC (`…Z`) as Magvault writes them. Report only; no code changed. Earlier reports in this folder: `phase2-slice1-test-elever-20261202.md`, `phase2-slice1-retest-9839732-20261202.md`, `phase2-prepare-retest-192a09a-20261202.md`.

## Summary
| Step | Result |
|---|---|
| 0. Pull, build, install (elever + rafiki) | **PASS** |
| 1. Producer account setup from `docs/phase2.md` | **PASS with two setup gaps** (the doc's commands alone were not enough; see "Permission surprises" 1 and 2) |
| 2. Producer TUI: header "producer (read-only)" | **PASS** |
| 2. Producer TUI: create a real project, frame rate required | **PASS** |
| 2. Producer TUI: approve a temp | **PASS** |
| 2. Producer TUI: merge a temp into a real project | **PASS** |
| 2. 320p jobs for moved mags, magcards rewritten, old card backed up | **PASS** (only the newest backup is kept; see note) |
| 3. CLI parity: `create / approve / merge / rename / close` (+ `reopen`, `requirements`) | **PASS** |
| 3. Refusals: temp with mags can't be closed; merged temp can't be reopened | **PASS** (both refused by serve and logged as WARN) |
| 4. Client card update on rafiki (`magvault sync`) | **PASS** for local staging (4 cards). Field set: **N/A** (RETEST1 has only a master, which holds no mags, and it is not mounted) |
| 5. `tests/e2e-phase1.sh` once as root | **FAIL** on the one requested run (setup race, check 1). A diagnostic second run **passed** (106 checks) |
| 5. `cargo test` once | **PASS** (93 passed, 0 failed) |

## 0. Commit and install
- elever: `/home/magvault/magvault` was fast-forwarded as magvault from 584010a to **8f053b3** ("Phase 2 slice 2: Project manager"), with 4c89dfa in between. The worktree was clean.
- Backup in `/home/magvault/backup-20261202-pre8f053b3/`: the old binary `magvault.192a09a` (f0c70265…7ec9), `magvault-helper.192a09a` (84ddbcf3…4ae6), `config/`, `etc-magvault/`, the unit file, a `.backup` of the DB, and `perms-before.txt`. A ZFS snapshot `wildraid/magvault/db@pre-8f053b3` was also taken.
- `cargo build --release` passed. The binary and helper were installed as before (stop serve, `install`, start serve; active).
- Installed sha256 (elever = rafiki):
  - `magvault`: **6d5929d5ffc9fe0ecf27c960c31163801bf9ccfbf971ae7102ceea9ea168b82b**
  - `magvault-helper`: **84ddbcf35abd21486260078f174e4496740a85cf0825f3ca4c9046f21e6b4ae6** (unchanged from 192a09a; rafiki `/usr/lib/magvault/magvault-helper` has the same hash)
- rafiki: the old client was backed up to `~/mvclient-bin/old-20261202-pre8f053b3/`. The binaries were copied elever → rafiki host to host with scp, and sha256 was checked on both hosts.
- Old rafiki sessions: none were running. No magvault processes and no screen session; rafiki had rebooted at 19:51 SAST, so the 18:40 `screen` session was gone. Nothing needed restarting.
- On start, serve created `.incoming/.producer` (2770) and `.incoming/.producer-results` (2750), both group `magvault`.

## 1. Producer account setup
The commands from "Server setup for the producer" were run as root, exactly as written, with `<db>` = `/srv/magvault/db` and `<mags>` = `/srv/magvault/mags`:
```
groupadd magvault-producer
useradd -m -g magvault-producer -s /bin/bash magvault-producer
usermod -aG magvault-producer magvault
chgrp -R magvault-producer /etc/magvault && chmod -R g+rX /etc/magvault
chgrp magvault-producer /srv/magvault/db /srv/magvault/db/magvault.sqlite
chmod 2750 /srv/magvault/db && chmod 0640 /srv/magvault/db/magvault.sqlite
chgrp magvault-producer /srv/magvault/mags/.incoming/.producer /srv/magvault/mags/.incoming/.producer-results
chmod 2770 /srv/magvault/mags/.incoming/.producer && chmod 2750 /srv/magvault/mags/.incoming/.producer-results
```
- The result: `magvault-producer` is uid 1001 with group magvault-producer (gid 1002), and `magvault` is in groups magvault, magvault-spool and magvault-producer. `<mags>` and `<mags>/.incoming` were already 0755, so the "pass through" line needed no command.
- **Gap 1: config not readable.** The first `magvault projects` as the producer failed:
  ```
  error: cannot read /home/magvault/config/path.conf: Permission denied (os error 13)
  ```
  On elever, `/etc/magvault` holds only `config-dir`, which points to `/home/magvault/config`. `/home/magvault` is `drwxr-x--- magvault:magvault`. The doc's `/etc/magvault` step doesn't reach the real config. Applying the doc's intent ("config: readable by the group") to the real folder, with the narrowest change, fixed it:
  ```
  setfacl -m g:magvault-producer:x /home/magvault
  chgrp -R magvault-producer /home/magvault/config && chmod -R g+rX /home/magvault/config
  ```
- **Gap 2: serve couldn't read the producer's requests until it was restarted.** The first TUI create came back as:
  ```
  refused: bad request: not a magvault-request/1 file
  ```
  The result file said `status: refused / project: / message: bad request: not a magvault-request/1 file`. **There was no line in the daily log.**
  - Cause: serve was started before the `usermod`, so its process groups were `108 1001` without 1002. A request is written 0660 as `magvault-producer:magvault-producer`, so serve couldn't read it. `apply_spool` turns the read error into an empty text (`unwrap_or_default`), which then fails the format check.
  - `systemctl restart magvault-serve` fixed it (groups `108 1001 1002`). Everything after that worked. The setup section doesn't mention restarting serve.
- **SSH login:** I used `sudo -u magvault-producer -i` from the elever admin account, not SSH. The doc only says "SSH login: its own key or password". No key or password was set, so the account is locked (`passwd -S`: `L`). sshd has no AllowUsers or AllowGroups rule and `PasswordAuthentication yes`, so SSH would work once a key or password is set. That wasn't done, to avoid adding a credential.
- **The producer's access, checked:**
  - it can't write the DB file or the DB folder, or write `/srv/magvault/logs`;
  - it can't list `.incoming/.clients` or the client mag folders (`2770 magvaultclient:magvault-spool`);
  - it can read the DB, the heartbeat and the results;
  - `magvault projects`, `projects --all` and `project-log` work.
- **`magvault ui` as the producer:** it starts. The dashboard shows `MAGVAULT · server · Dashboard · magvault-producer · producer (read-only)  serve alive`, with "1 open real · 6 temp (T) · 0 closed", "6 mag(s) in temp projects" and "2 320p job(s) queued".

## 2. Producer TUI
The TUI was driven by the pty keyboard bot (150x42), as magvault-producer through `sudo -i`. Screen dumps are in `/home/magvault-producer/s2/` on elever.
- **Header:** `… Project manager · magvault-producer · producer (read-only) … serve alive`. **PASS.**
- **Create a real project:** `n`, name `S2TuiReal`, then Enter with the frame rate left as "required". The form stayed open and showed `a frame rate is required (24, 25, 30, 50 or 60)`; nothing was sent. With 25 fps selected (←→), Enter gave `real project S2TuiReal created (requires 25 fps)`. **PASS.**
  - Log: `2026-12-02T19:02:06Z INFO project create by magvault-producer: real project S2TuiReal created (requires 25 fps)`
  - Project log: `Real project created by magvault-producer (requires 25 fps)`
- **Approve:** TestTemp (T) (1 mag, `20110501_a764b097…`), `a`, name changed to `S2TuiApproved`. The answer was `TestTemp (T) approved as real project S2TuiApproved (renamed from TestTemp): 1 mag(s), 1 320p job(s) queued`. **PASS.**
  - DB: kind real, approved_at `2026-12-02T19:05:51Z`, approved_by `magvault-producer`.
  - Project log: `Approved as a real project by magvault-producer (renamed from TestTemp): 1 mag(s), 1 320p job(s) queued`
- **Merge:** RetestClient (T) (50 fps, 1 mag, `20261127_ab6b0673…`), `m`, picked `S2TuiReal`, Enter. The confirmation read `Merge RetestClient (T) into S2TuiReal? Its 1 mag(s) move to S2TuiReal; their 320p jobs are queued; the temp is closed. Requirements differ (50 fps vs 25 fps): mags that do not meet them are logged to S2TuiReal. [ y Send to serve ]`. After `y`, the answer was `RetestClient (T) merged into S2TuiReal: 1 mag(s), 1 320p job(s) queued; 1 mag(s) do not meet its requirements (project log)`. **PASS.**
  - The temp is now closed, with approved_by magvault-producer.
  - Both project logs record it. RetestClient: `Merged into S2TuiReal [863c90da-eb13-40a0-9fd8-71c9c2bdc61f] by magvault-producer: 1 mag(s)`. S2TuiReal: `Temp RetestClient [a067401c-…] merged in by magvault-producer: 1 mag(s), 1 320p job(s) queued`, plus a WARN `Mag 20261127_ab6b0673…: frame rate 50 fps (project requires 25 fps)`.
- **320p jobs:** queued `a764b097` (S2TuiApproved, 2 clips) and `ab6b0673` (S2TuiReal, 1 clip), both `requested_by magvault-producer`. **PASS.**
- **Server magcards:** both were rewritten (`project_uuid`, `project_name`, `project_kind: real`; `project_requirements` dropped). The previous card is in `.magvault/magcard.<stamp>.backup`, and its sha256 equals the card recorded before the change (f6b88048… and c81b26a4…). **PASS.**
  - Note: only the newest backup is kept, by design (`reconcile.rs`: "Only the newest backup is kept"). For the two CLI mags that were changed twice (approve then rename, merge then rename), the original temp card is gone. The backup that's left is the intermediate card.
- **TUI speed:** the bot's `seek` took about 100 s per selection on these lists. That's driver behaviour, not Magvault.

## 3. CLI parity (as magvault-producer, two actions as magvault)
```
$ magvault projects create S2CliReal
error: refused by serve: a frame rate is required (24, 25, 30, 50 or 60); resolution and GOP are optional
[rc=1]
$ magvault projects create S2CliReal --require-fps 25 --notes slice2 cli test
real project S2CliReal created (requires 25 fps)
  project 55e4c8a4-d73d-47bc-b314-ae1333fbbe4f
[rc=0]
$ magvault projects create s2clireal --require-fps 25
error: refused by serve: an open real project is already named "S2CliReal" (55e4c8a4-d73d-47bc-b314-ae1333fbbe4f); pick another name, or merge into it
[rc=1]
$ magvault projects approve UploadTemp --name S2CliApproved
UploadTemp (T) approved as real project S2CliApproved (renamed from UploadTemp): 1 mag(s), 1 320p job(s) queued
[rc=0]
$ magvault projects merge ForgeReal --into S2CliReal
ForgeReal (T) merged into S2CliReal: 1 mag(s), 1 320p job(s) queued; 1 mag(s) do not meet its requirements (project log)
[rc=0]
$ magvault projects rename S2CliReal --name S2CliRenamed
S2CliReal renamed to S2CliRenamed
[rc=0]
$ magvault projects close RetestTemp
error: refused by serve: RetestTemp (T) holds 1 mag(s); a temp with mags is merged or approved, not closed
[rc=1]
$ magvault projects reopen RetestClient
error: refused by serve: RetestClient (T) was merged into 863c90da-eb13-40a0-9fd8-71c9c2bdc61f; a merged temp is not reopened
[rc=1]
$ magvault projects merge RetestClient --into S2CliRenamed
error: refused by serve: RetestClient (T) is closed
[rc=1]
$ magvault projects approve S2CliRenamed
error: refused by serve: S2CliRenamed is already a real project
[rc=1]
$ magvault projects close S2CliRenamed
S2CliRenamed closed (hidden from ingest)
[rc=0]
$ magvault projects reopen S2CliRenamed
S2CliRenamed reopened
[rc=0]
=== as magvault (admin)
$ magvault projects requirements S2CliRenamed --require-resolution HD
S2CliRenamed now requires 25 fps · HD
[rc=0]
$ magvault projects rename S2CliApproved --name S2CliApproved2
S2CliApproved renamed to S2CliApproved2
[rc=0]
```
Every action and refusal is in the daily log, with the account taken from the file owner:
```
2026-12-02T19:10:06Z  WARN   project   create by magvault-producer refused: a frame rate is required (24, 25, 30, 50 or 60); resolution and GOP are optional
2026-12-02T19:10:08Z  INFO   project   create by magvault-producer: real project S2CliReal created (requires 25 fps)
2026-12-02T19:10:10Z  WARN   project   create by magvault-producer refused: an open real project is already named "S2CliReal" (55e4c8a4-…); pick another name, or merge into it
2026-12-02T19:10:12Z  INFO   project   approve by magvault-producer: UploadTemp (T) approved as real project S2CliApproved (renamed from UploadTemp): 1 mag(s), 1 320p job(s) queued
2026-12-02T19:10:14Z  WARN   project   project S2CliReal: Camera footage does not meet project requirements. Mag 20150101_05aaef20-…: frame rate 50 fps  mixed (project requires 25 fps)
2026-12-02T19:10:14Z  INFO   project   merge by magvault-producer: ForgeReal (T) merged into S2CliReal: 1 mag(s), 1 320p job(s) queued; 1 mag(s) do not meet its requirements (project log)
2026-12-02T19:10:16Z  INFO   project   rename by magvault-producer: S2CliReal renamed to S2CliRenamed
2026-12-02T19:10:18Z  WARN   project   close by magvault-producer refused: RetestTemp (T) holds 1 mag(s); a temp with mags is merged or approved, not closed
2026-12-02T19:10:20Z  WARN   project   reopen by magvault-producer refused: RetestClient (T) was merged into 863c90da-…; a merged temp is not reopened
2026-12-02T19:10:22Z  WARN   project   merge by magvault-producer refused: RetestClient (T) is closed
2026-12-02T19:10:24Z  WARN   project   approve by magvault-producer refused: S2CliRenamed is already a real project
2026-12-02T19:10:27Z  INFO   project   close by magvault-producer: S2CliRenamed closed (hidden from ingest)
2026-12-02T19:10:29Z  INFO   project   reopen by magvault-producer: S2CliRenamed reopened
2026-12-02T19:10:31Z  INFO   project   requirements by magvault: S2CliRenamed now requires 25 fps · HD
2026-12-02T19:10:33Z  INFO   project   rename by magvault: S2CliApproved renamed to S2CliApproved2
```
- 320p jobs were queued for `ea289188` (S2CliApproved2, 1 clip) and `05aaef20` (S2CliRenamed, 4 clips). Their server cards were rewritten and the newest backup is in `.magvault/`.
- `projects --all` lists ForgeReal (T) and RetestClient (T) as `· closed`.
- **Serve down:** with serve stopped for a moment, `magvault projects create S2Down --require-fps 25` gave `error: serve down: stopped at 2026-12-02T19:18:28Z; the Project manager needs serve running (nothing was sent)` (rc 1). The spool was empty. Serve was started again; it is active with groups `108 1001 1002`.
- An empty temp couldn't be closed because there is no empty temp in the live DB (temps come from clients). The e2e covers that case.

## 4. Client card update (rafiki)
Before the sync, `~/mvclient/config` and the staged cards were copied to `~/mvtest-20261202/s2-pre-sync/`. Then `~/magvault.sh sync` (rc 0):
```
assigned  20110501_a764b097-ce01-479f-b152-bb933e57167f  now in project S2TuiApproved  (local staging; card rewritten)
assigned  20150101_05aaef20-2326-4ced-8def-15d426417619  now in project S2CliRenamed  (local staging; card rewritten)
assigned  20261127_ab6b0673-c7b4-4aee-b463-9f2a91447121  now in project S2TuiReal  (local staging; card rewritten)
assigned  20261127_ea289188-1962-4997-9c27-d48239c1b766  now in project S2CliApproved2  (local staging; card rewritten)
0 synced, 0 failed
```
- The client log has `DEBUG gate call assignments`, plus one INFO `sync` line per mag (`Mag …: magcard now in project … (local staging; previous card backed up)`).
- **Card diff** (ea289188, backup → new card):
  - `project_name` changed from UploadTemp to S2CliApproved2;
  - `project_kind` changed from temp to real;
  - `project_requirements: fps=50 res=HD` and `project_notes: sec7 upload test` were removed;
  - `project_uuid` (unchanged on approve) and every other line are untouched.
- The backup `.magvault/magcard.20261202-191113.backup` is byte-identical to the pre-sync copy.
- `assignments.cache` was written. The 7 `RETEST_NOSET` staged mags, which aren't in the server DB, were left alone.
- **Once only:** a second `sync` printed no `assigned` lines and logged no INFO. **PASS.**
- **Field set: N/A.** RETEST1 has only a master (`/dev/sda` ST320LM010, W627QYFM, label RETEST1_M). It holds no mags and isn't mounted (`usb status`: "set not mounted"). It wasn't mounted or written. The e2e covers the field-set rewrite on loop sets.

## 5. Regression
- **`cargo test`** (as magvault in `/home/magvault/magvault`): `test result: ok. 93 passed; 0 failed` (plus 0 in the helper). **PASS.**
- **`tests/e2e-phase1.sh`** as root from a fresh clone at 8f053b3 (`/wildraid/mvtest-20261202/repo5`). The requested single run **FAILED** at the first check (35 s, including the release build):
  ```
  == setup: server, client (local test transport), serve
  error: serve down: not running; the Project manager needs serve running (nothing was sent)
    FAIL create real project Field
  ```
  - Likely cause: a race in the test setup. The script waits for `^alive` in the clients' heartbeat (`.incoming/.results/serve.alive`), but `projects create` checks the producer's heartbeat (`.incoming/.producer-results/serve.alive`), which serve writes just after. In the work dir, both files have the same mtime (`19:12:34.710`), so the create ran before the second file existed. This is my reading from the files and the script; I didn't change or test any fix.
  - Loops and mounts were clean after the run (the trap cleaned up).
- A **diagnostic second run** (not requested; done only to see whether the failure repeats) **PASSED**: `106 ok, 0 FAIL, ALL PHASE 1 E2E CHECKS PASSED`, 7m39.7s, `(TUI Prepare drives: master /dev/loop9, slave /dev/loop90)`. Afterwards, no leftover loops, no `/media` mounts and no `/etc/magvault/allow-loop-devices`.
- The live serve ran the whole time. The e2e uses its own serve and work dir.

## Permission and logging surprises
1. **Setup doc vs. elever layout:** the real config is `/home/magvault/config` (through `/etc/magvault/config-dir`), and `/home/magvault` is 0750. The doc's `/etc/magvault` chgrp doesn't make it readable, so the group needs read access on the config folder and traverse on `/home/magvault`. This was done with an ACL plus chgrp (see 1).
2. **Serve must be restarted after `usermod -aG magvault-producer magvault`.** Until then, every producer request is refused as `bad request: not a magvault-request/1 file`, which hides the real cause (EACCES on read).
3. **Bad requests are not logged.** The parse-error refusal writes a result file but no daily-log line. Only refusals from `apply` are logged as WARN.
4. **Server magcard ownership changes on rewrite.** Cards rewritten by serve go from `-rw-rw---- magvaultclient:magvault-spool` to `-rw-r--r-- magvault:magvault-spool`. The new `.magvault/` folder is `drwxr-sr-x magvault:magvault-spool`. I saw no effect on the tests; reported only.
5. **Only the newest server card backup is kept,** so after two changes the original temp card is no longer on disk (the project log still records each change).
6. The producer account has no SSH credential after the documented setup (it's locked). The doc leaves the key or password to the admin.
7. `/etc/magvault` is now group magvault-producer (recursive). The e2e still created and removed `allow-loop-devices` there without trouble.

## State changes and leftovers
- **elever, accounts and permissions:**
  - new user `magvault-producer` (uid 1001) and group (gid 1002);
  - `magvault` added to that group;
  - `/etc/magvault` is group magvault-producer, g+rX;
  - `/srv/magvault/db` is 2750 and `magvault.sqlite` 0640, both group magvault-producer;
  - `.producer` is 2770 and `.producer-results` 2750, both group magvault-producer;
  - `/home/magvault/config` is group magvault-producer, g+rX;
  - ACL `g:magvault-producer:x` on `/home/magvault`.
- **elever, live DB:**
  - new real projects S2TuiReal, S2TuiApproved (was TestTemp), S2CliRenamed (was S2CliReal; 25 fps · HD) and S2CliApproved2 (was UploadTemp);
  - RetestClient (T) and ForgeReal (T) are closed (merged);
  - open temps left: NewTemp, RetestTemp;
  - 4 new queued 320p jobs (6 in all);
  - 4 server magcards rewritten, each with one backup.
- **elever, files:**
  - backup `/home/magvault/backup-20261202-pre8f053b3/` and snapshot `wildraid/magvault/db@pre-8f053b3`;
  - scratch in `/wildraid/mvtest-20261202/`: `repo5` (clone with `target/e2e1-work`), `build-8f053b3.*`, `s2-regress*.sh`, `s2-cargo-test.log`, `s2-e2e-phase1.log`, `s2-e2e-phase1-run2.log`, `s2-summary.txt` and loop lists;
  - `/home/magvault-producer/tui_pty.py` and `/home/magvault-producer/s2/` (scripts, screen dumps, `cli.sh`);
  - `/tmp/tui_pty-s2.py`.
- **rafiki:**
  - client binary 8f053b3 in `~/mvclient-bin/`, with the old one in `~/mvclient-bin/old-20261202-pre8f053b3/`;
  - 4 staged cards rewritten, each with one `.magvault/` backup;
  - `~/mvclient/config/assignments.cache`;
  - pre-sync copies in `~/mvtest-20261202/s2-pre-sync/`.
  - No USB drive was wiped, prepared or mounted; RETEST1 is unchanged (half-prepared master).
- **Not touched:** zmag, the OS disks, the recovery partition, TESTSET1, the A039 card and any real camera card. No media went through the test box.
