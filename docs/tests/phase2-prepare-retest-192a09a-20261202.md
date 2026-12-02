# Prepare flake retest of 192a09a on elever (server) + rafiki (client) — 2 Dec 2026

Tested 17:55–18:40 SAST (UTC+2). Report only; no code changed. Earlier reports in this folder: `phase2-slice1-test-elever-20261202.md` (0faf4bb), `phase2-slice1-retest-9839732-20261202.md` (9839732).

## Commit and install
- elever: `/home/magvault/magvault` fast-forwarded 69d0095 → **192a09a** ("tests: harden the TUI Prepare selection in the Phase 1 e2e (elever flake)"). The diff from 9839732 touches only `docs/phase2.md`, `docs/tests/*`, `tests/e2e-phase1.sh`, `tests/tui_pty.py` and the new `tests/tui_pty_fake_list.py`: **no `src/` change**, so the release binary is byte-identical to the 9839732 one (sha256 f0c70265…7ec9; helper 84ddbcf3…).
- Built release, installed binary + helper as before (serve restarted, active). Backup of the previous binaries: `/home/magvault/backup-20261202-pre192a09a/`.
- rafiki: same binary + helper copied elever → rafiki host to host; sha256 identical on both (binary f0c70265…, helper 84ddbcf3…; `/usr/lib/magvault/magvault-helper` also 84ddbcf3…). Old client backed up in `~/mvclient-bin/old-20261202-pre192a09a/`.
- e2e ran from a fresh clone at 192a09a in `/wildraid/mvtest-20261202/repo3` (scratch data stays on wildraid).

## Summary
| Priority | Result |
|---|---|
| 1. Phase 1 e2e ×3 as root, six snap loops attached | **PASS** (3/3 runs: 90 checks, "ALL PHASE 1 E2E CHECKS PASSED") |
| 2. Phase 1 e2e under load | **PASS** (2 runs, see notes) |
| 3. Regression: `cargo test`, `tests/e2e.sh` | **PASS** (83 unit tests; Phase 0 36 checks) |
| 4. Manual Prepare on real USB sticks | **PASS** for the master confirm-then-Esc; slave step **not reached** (needs a prepared master; not done) |

## Priority 1
The six snap loop devices (`/dev/loop0`–`loop5`: core24 ×2, snapd ×2, hwctl ×2) stayed attached for every run; the pre-run `losetup -a` showed no other loops. Runs were sequential, as root, in `repo3`.

| Run | Wall time | Checks | End line | First check | Captured line |
|---|---|---|---|---|---|
| 1 | 5m15.8s | 90 ok, 0 FAIL | ALL PHASE 1 E2E CHECKS PASSED | `ok  bot seek: from mid-list, slow redraws, prefix names: picks exactly /dev/loop6` | `(TUI Prepare drives: master /dev/loop9, slave /dev/loop90)` |
| 2 | 5m19.5s | 90 ok, 0 FAIL | ALL PHASE 1 E2E CHECKS PASSED | same | `(TUI Prepare drives: master /dev/loop9, slave /dev/loop90)` |
| 3 | 5m11.4s | 90 ok, 0 FAIL | ALL PHASE 1 E2E CHECKS PASSED | same | `(TUI Prepare drives: master /dev/loop9, slave /dev/loop90)` |

- The "bot seek" check (a stand-in list that starts mid-list, redraws slowly, with prefix names) is the new check 1 of the "keyboard bot" section; it picks exactly `/dev/loop6` every time.
- The real flake case (prefix-colliding names `loop9` / `loop90` next to the six snap rows) is exercised in all three runs. The TUI Prepare step now waits for the "WILL BE DESTROYED" line to name `/dev/loop9` for the master and `/dev/loop90` for the slave, and it passed each time.
- No FAIL, so no screen dump. After each run no leftover loops, mounts under `/media`, or `/etc/magvault/allow-loop-devices`.

## Priority 2 (under load)
- **Run A:** a loop of `cargo clean && cargo build --release` + `cargo test` in a scratch clone (`repo4`) ran in parallel as magvault (6 builds, ~30 s each). Load average at start 1.97, at end 4.50 (24 CPUs). Result: **90 ok, ALL PHASE 1 E2E CHECKS PASSED**, 5m20.9s, same Prepare line (master `/dev/loop9`, slave `/dev/loop90`).
- **Run B (heavier):** 28 busy-loop CPU burners for the whole run (load average 6.6 at start, **28.0** at end, 24 CPUs). Result: **90 ok, ALL PHASE 1 E2E CHECKS PASSED**, 5m40.9s, same Prepare line. The scratch cargo loop did not run in this one (a stale stop-file from run A ended it at once), so the load was the burners only.
- No scrub of wildraid was started; zmag was not touched. The last pool scrub stays 27 Nov, 0 errors.

## Priority 3
- `cargo test`: 83 passed, 0 failed (plus 0 in the helper).
- `tests/e2e.sh` (Phase 0), run as magvault: 36 ok, "ALL E2E CHECKS PASSED", 3m40.7s.

## Priority 4: not run
- rafiki session: the 16:55 session (PID 16876, 0faf4bb, foreground on pts/0, idle: no `.incoming` files, no rsync) ignored SIGTERM and SIGINT (the TUI catches them), so it was stopped with SIGHUP (default action). It is gone. It was relaunched on the current binary detached in `screen` (tmux is not installed): session `18952.magvault-test`, magvault PID 18954. Attach with `screen -r magvault-test`.
- The real USB drives on rafiki are not usable for Prepare without writing to them:
  - `sdb`: Seagate ST320LM010-1KJ15C, serial W627QYFM, 298.1 GB, ext4, label RETEST1_M, set master
  - `sdc`: Seagate ST500LM021-1KJ152, serial W6240NGS, 465.8 GB, ext4, label RETEST1_S, set slave
  - `sda`: card reader "STORAGE DEVICE" (serial 000000000830) holding the 59.2 GB exFAT A039 Panasonic card (real camera card; mounted at /run/media/rafiki/A039)
- Opened Prepare + `d` on rafiki through the pty driver: the popup lists `/dev/sdb is the master of field set RETEST1 … a set drive is never offered for Prepare` and the same for `/dev/sdc`; no pickable drive. To exercise it, both RETEST1 drives would have to be wiped first (`wipefs`). The task said nothing may be written, so I did not. Nothing was written: `lsblk` (model, serial, fstype, label, UUID) for sda/sdb/sdc is identical before and after.
- The slave step cannot be reached without first preparing (writing) a master. The loop-device version of this exact flow passes in the e2e (priority 1).

## New leftovers (earlier ones untouched)
- elever: `/wildraid/mvtest-20261202/` gained `repo3`, `repo4` (clones), logs `p1-run{1,2,3}.log`, `p2-run.log`, `p2b` output in `repo3/`, `p3-e2e0.log`, helper scripts; backup `/home/magvault/backup-20261202-pre192a09a/`. No live-DB changes.
- rafiki: `~/mvclient-bin/old-20261202-pre192a09a/`, `~/mvclient-bin/tui_pty-192a09a.py`, a detached `screen` session `magvault-test` running the TUI, `~/mvtest-20261202/tui/p0.*`.
- At the time of the first write-up, no USB drives had been wiped. The follow-up below wiped only the two authorized RETEST1 sticks. zmag, the OS SSD, TESTSET1 and the A039 card were not touched.

## Priority 4 follow-up (18:48–18:53 SAST) — after Wium approved wiping RETEST1

Wium authorized wiping the two RETEST1 sticks and running the confirm-then-Esc Prepare check. Nothing was prepared (no format, no `magvault-backup.txt`).

### Wipe (authorized, before the TUI check)
Each drive was re-identified by serial in `/dev/disk/by-id` immediately before `wipefs -a`. Device letters had not changed.

| Role | by-id | Resolved to | Model | Serial | Size (lsblk) | Before wipe |
|---|---|---|---|---|---|---|
| smaller / intended master | `ata-ST320LM010-1KJ15C_W627QYFM` | `/dev/sdb` | ST320LM010-1KJ15C | W627QYFM | 298.1G | whole-disk ext4, label RETEST1_M, UUID 93cfe352-87c0-4272-98b6-ed10f002f899, not mounted |
| larger / intended slave | `ata-ST500LM021-1KJ152_W6240NGS` | `/dev/sdc` | ST500LM021-1KJ152 | W6240NGS | 465.8G | whole-disk ext4, label RETEST1_S, UUID b24dcfd4-443c-4a20-bdc9-9ddef4282320, not mounted |

`wipefs -a` was used on the disks themselves (no partitions). After wipe, both had no filesystem, label or UUID. Left untouched: `/dev/sda` (card reader serial 000000000830, A039 still mounted, UUID 6B09-B8C4) and rafiki's NVMe OS disk.

### Master confirm-then-Esc: **PASS**
Opened Prepare (`o` then `d`) on the current 192a09a binary (fresh pty launch; the `screen` session `magvault-test` was left running and not driven). After wipe both sticks were listed as unprepared:

```
  ▶ ST320LM010-1KJ15C · 320.1 GB · /dev/sdb  ·  not prepared
    ST500LM021-1KJ152 · 500.1 GB · /dev/sdc  ·  not prepared
```

(The TUI sizes are decimal GB; `lsblk` reports 298.1G / 465.8G.) The smaller stick (W627QYFM, `/dev/sdb`) was selected. Exact confirmation line:

```
ALL DATA ON THIS DRIVE (ST320LM010-1KJ15C · 320.1 GB · /dev/sdb) WILL BE DESTROYED.
```

It names the model and `/dev/sdb`. The serial is not shown on that line; the model ST320LM010-1KJ15C uniquely matches W627QYFM. The pane also had `Master   ST320LM010-1KJ15C · 320.1 GB · /dev/sdb` and `Esc  Cancel · nothing is written until sudo is accepted`.

Esc cancelled. The Ingest log line was: `prepare cancelled; nothing written`.

`lsblk` and `wipefs -n` after Esc were identical to the post-wipe baseline: sdb and sdc still had no filesystem, label or UUID; A039 and the NVMe OS disk were unchanged.

### Slave confirm-then-Esc: **not run**
Prepare opens as "step 1 of 2 · master". The slave step ("step 2 of 2 · slave of …") only appears after the master is actually prepared (sudo, format ext4, write `magvault-backup.txt`). That would write to W627QYFM. Wium only asked for confirm-then-Esc, so I stopped without preparing the master. The loop-device version of the slave confirmation (the "WILL BE DESTROYED" line must name the slave loop) already passes in the Phase 1 e2e.

### Leftovers from this follow-up
- The two RETEST1 sticks are now blank (no filesystem). The `screen` session `magvault-test` is still detached. New TUI captures: `~/mvtest-20261202/tui/p4a.*`, `p4b.*`.
