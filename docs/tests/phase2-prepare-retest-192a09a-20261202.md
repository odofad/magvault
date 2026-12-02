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
| 4. Manual Prepare on real USB sticks | **NOT RUN** (see below) |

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
- No USB drives wiped; zmag, the OS SSD, TESTSET1 and the A039 card untouched.
