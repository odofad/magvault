# Slice 2 retest of 4fd5e5b on elever (server) + rafiki (client) — 2 Dec 2026

Tested 21:51–22:18 SAST (UTC+2); log lines are UTC (`…Z`). Report only; no code changed. Previous report: `phase2-slice2-project-manager-8f053b3-20261202.md`.

## Summary
| Step | Result |
|---|---|
| 0. Pull, back up, build, install | **PASS** (binary unchanged; nothing to copy to rafiki) |
| 0. Undo last round's extra permissions | **DONE** (restored to the original) |
| 1. Producer setup: the five documented steps as written | **PASS** (no code or extra ACL; `useradd` and `groupadd` failed because the account already existed, as expected) |
| 1. `magvault ui` as producer shows "producer (read-only)" | **PASS** |
| 2. `tests/e2e-phase1.sh` as root, run 1 | **PASS**: 106 ok, 0 FAIL |
| 2. run 2 | **PASS**: 106 ok, 0 FAIL |
| 2. run 3 | **PASS**: 106 ok, 0 FAIL |
| 3. Functional check: create + approve as producer, logged, cards rewritten with a backup | **PASS** |

## 0. Commit, backup, install
- `/home/magvault/magvault` was fast-forwarded as magvault from 8f053b3 to **4fd5e5b** ("Slice 2 hardware-test fixes: e2e heartbeat race, producer setup docs"). The diff from 8f053b3 touches only `docs/phase2.md`, the 8f053b3 report in `docs/tests/`, `tests/e2e-phase1.sh` and `tests/e2e.sh`: **no `src/` change**.
- Backup in `/home/magvault/backup-20261202-pre4fd5e5b/`: binary and helper (`.8f053b3`), config, `/etc/magvault`, the unit file, a DB `.backup`, and `perms-before.txt`. ZFS snapshot `wildraid/magvault/db@pre-4fd5e5b`.
- `cargo build --release` finished in 0.29 s with nothing to rebuild. The built binary is byte-identical to the installed one, so there was **no reinstall and no copy to rafiki**:
  - `magvault` 6d5929d5ffc9fe0ecf27c960c31163801bf9ccfbf971ae7102ceea9ea168b82b
  - `magvault-helper` 84ddbcf35abd21486260078f174e4496740a85cf0825f3ca4c9046f21e6b4ae6
  - Both are the same on elever. rafiki still has the same pair from last round and was not touched.

### Permission restore (the extras from last round)
State before the restore (from `perms-before.txt`): `/home/magvault` `drwxr-x--- magvault:magvault` with the ACL `group:magvault-producer:--x`; `/home/magvault/config` and its two files `magvault:magvault-producer` (modes 0755 / 0644).
```
setfacl -x g:magvault-producer /home/magvault
chgrp -R magvault /home/magvault/config
setfacl -b /home/magvault          # drops the leftover empty mask
```
- My first `chgrp -R magvault:magvault …` was a typo (`chgrp: invalid group: 'magvault:magvault'`) and changed nothing. I re-ran it with just the group.
- State after: `/home/magvault` `drwxr-x--- magvault:magvault`, no ACL; `/home/magvault/config` `drwxr-xr-x magvault:magvault`; `magvault.conf` and `path.conf` `-rw-r--r-- magvault:magvault`; no ACL on the config. Modes never changed, because `g+rX` had added nothing to 0755/0644.
- As a baseline, the producer then failed as before: `error: cannot read /home/magvault/config/path.conf: Permission denied (os error 13)`.
- Not undone, because they're part of the old doc: `/etc/magvault` (group magvault-producer), the db folder and file, and the `.producer` / `.producer-results` folders.
- **The account already existed from the previous run:** user `magvault-producer` (uid 1001) and group (gid 1002) were left as they were, and `magvault` was already in the group. A fully fresh-account run was therefore not tested.

## 1. Producer setup (the five steps in `docs/phase2.md`, as written)
The placeholders were `<config>` = `/home/magvault/config`, `<home>` = `/home/magvault`, `<db>` = `/srv/magvault/db`, `<mags>` = `/srv/magvault/mags`. No other change was made.
```
# 1
$ groupadd magvault-producer
groupadd: group 'magvault-producer' already exists          [rc=9]
$ useradd -m -g magvault-producer -s /bin/bash magvault-producer
useradd: user 'magvault-producer' already exists            [rc=9]
$ usermod -aG magvault-producer magvault                    [rc=0]
# 2  chgrp/chmod /etc/magvault [rc=0]; chgrp/chmod <config> [rc=0]; setfacl -m g:magvault-producer:x /home/magvault [rc=0]
# 3  chgrp, chmod 2750 / 0640 on <db> [rc=0]
# 4  chgrp, chmod 2770 / 2750 on .producer / .producer-results [rc=0]
# 5  systemctl restart magvault-serve [rc=0]
```
- Steps 2–5 worked as written, and the config step is now in the doc. serve is active with groups `108 1001 1002`. The ACL is back on `/home/magvault` as `group:magvault-producer:--x`.
- Because the account and the group membership already existed, serve already had group 1002 before this restart. The restart was therefore harmless but not a real test of the "restart after `usermod`" requirement. That was shown last round, when its absence caused `bad request: not a magvault-request/1 file`.
- As the producer (`sudo -u magvault-producer -i`; the account is still locked, `passwd -S` shows `L`), `magvault projects` listed all projects (rc 0).
- **`magvault ui`** (pty bot): the header reads `MAGVAULT · server · Dashboard · magvault-producer · producer (read-only)   serve alive`. The dashboard shows `5 open real · 2 temp (T) · 2 closed`. The Project manager screen has the same header. **PASS.**

## 2. `tests/e2e-phase1.sh` as root, three runs in a row
Run from a fresh clone at 4fd5e5b (`/wildraid/mvtest-20261202/repo6`), one after another, with the live serve running.

| Run | Ended (UTC) | Wall time | Checks | Result | Prepare drives |
|---|---|---|---|---|---|
| 1 | 20:01:30Z | 8m18.7s | 106 ok, 0 FAIL | ALL PHASE 1 E2E CHECKS PASSED, rc 0 | master /dev/loop9, slave /dev/loop90 |
| 2 | 20:09:11Z | 7m41.3s | 106 ok, 0 FAIL | ALL PHASE 1 E2E CHECKS PASSED, rc 0 | same |
| 3 | ~20:17Z | 7m41.7s | 106 ok, 0 FAIL | ALL PHASE 1 E2E CHECKS PASSED, rc 0 | same |

- **No run failed with `serve down: not running; the Project manager needs serve running`.** The only "serve down" text in each log is the section title `== committer down: gate up, serve down → …`, an intended test.
- After each run, `losetup -a` was identical to before, with no `/media` mounts and no `allow-loop-devices` file.

## 3. Functional check as magvault-producer
```
$ magvault projects create S2RetestReal --require-fps 25 --notes 4fd5e5b retest
real project S2RetestReal created (requires 25 fps)
  project 955adf42-b2b5-4710-845f-508a0153130a                [rc=0]
$ magvault projects approve NewTemp --name S2RetestApproved
NewTemp (T) approved as real project S2RetestApproved (renamed from NewTemp): 1 mag(s), 1 320p job(s) queued   [rc=0]
```
- Daily log:
  - `2026-12-02T19:53:32Z INFO project create by magvault-producer: real project S2RetestReal created (requires 25 fps)`
  - `2026-12-02T19:53:34Z INFO project approve by magvault-producer: NewTemp (T) approved as real project S2RetestApproved (renamed from NewTemp): 1 mag(s), 1 320p job(s) queued`
- Project logs: `Real project created by magvault-producer (requires 25 fps)` and `Approved as a real project by magvault-producer (renamed from NewTemp): 1 mag(s), 1 320p job(s) queued`.
- DB: both projects are kind real, open, with approved_by `magvault-producer`. The mag `e5c2fb31` has a queued 320p job (requested_by magvault-producer).
- Magcard `20261127_e5c2fb31…`: before, it had `project_name: NewTemp`, `project_kind: temp` and `project_requirements: fps=25`. Now it has `project_name: S2RetestApproved`, `project_kind: real`, and no requirements line. A backup `.magvault/magcard.20261202-195334.backup` exists, and its sha256 (2ed8283c…) is that of the card before the change. **PASS.**

## Surprises
- The race was a timing issue, so three passes (7.5–8.5 min each) show it is no longer hit in these runs rather than proving it can never happen.
- A real fresh-account setup was not exercised (see above). The "restart serve" step was a no-op here.
- The rewritten server card is `magvault:magvault 0644`. I didn't record its owner before the rewrite; this mag (`e5c2fb31`) was committed by magvault on elever itself, not by a client.


## State changes and leftovers
- elever:
  - backup `/home/magvault/backup-20261202-pre4fd5e5b/` and snapshot `wildraid/magvault/db@pre-4fd5e5b`;
  - permissions: restored, then reapplied by the doc's steps (net effect: `/home/magvault/config` group magvault-producer g+rX and the `/home/magvault` ACL `--x`; see step 1);
  - live DB: new real projects S2RetestReal and S2RetestApproved (was NewTemp); the only open temp left is RetestTemp; one more queued 320p job (7 in all);
  - one server magcard rewritten with a backup;
  - scratch in `/wildraid/mvtest-20261202/`: `repo6` (clone with `target/e2e1-work`), `s2r-*` logs and scripts; `/home/magvault-producer/s2/` has new `h.script`, `r.sh` and dumps.
- rafiki: untouched (no new binary, no sync, no USB action).
- Not touched: zmag, the OS disks, the recovery partition, TESTSET1, the A039 card and any real card. No media went through the test box.
