# Slice 3 (Producer key + Job card) test of c044c85 on elever (server) + rafiki (client) — 2 Dec 2026

Tested 22:48–23:09 SAST (UTC+2); log lines are UTC (`…Z`). Report only; no code changed. Previous reports in this folder: `phase2-slice2-project-manager-8f053b3-20261202.md`, `phase2-slice2-retest-4fd5e5b-20261202.md`.

## Summary
| Step | Result |
|---|---|
| 0. Pull, back up, build, install, copy to rafiki, restart serve | **PASS** |
| Setup: serve running; client key label noted | **PASS**: label **`rafiki`** |
| 1. Normal key: `magvault jobcard` shows `operator`; CLI edit refused; TUI `e` refused | **PASS** (one cosmetic surprise: doubled `error: error:`) |
| 2. Producer key: `producer_keys: rafiki`, role becomes `producer` | **PASS** (took effect within the 6 s I waited, no restart) |
| 3. Edits: one CLI change, one TUI change | **PASS** (both applied) |
| 4. Logging: "client key rafiki" in project log and server log | **PASS** (surprises below) |
| 5. `cargo test` once | **PASS**: 94 passed, 0 failed |
| 5. `tests/e2e-phase1.sh` once as root | **PASS**: 115 ok, 0 FAIL |

## 0. Commit, install
- `/home/magvault/magvault` was fast-forwarded as magvault from 4fd5e5b to **c044c85** ("Phase 2 slice 3: producer key and Job card"). It touches `src/{client,gate,help,main,projects,serve}.rs`, `src/tui/*`, `docs/phase2.md` and `tests/e2e-phase1.sh`.
- Backup in `/home/magvault/backup-20261202-prec044c85/`: old binary and helper (`.4fd5e5b`), `config/` (including `magvault.conf`), `etc-magvault/`, the unit file, a DB `.backup` and `perms-before.txt`. ZFS snapshot `wildraid/magvault/db@pre-c044c85`.
- `cargo build --release` passed. The binary and helper were installed as before, and serve was restarted (active, groups `108 1001 1002`).
- sha256 (elever = rafiki):
  - `magvault`: **850d5be81e054a96a1728999e712b3d5414045dbe14be050a04ef139a7c09222**
  - `magvault-helper`: **84ddbcf35abd21486260078f174e4496740a85cf0825f3ca4c9046f21e6b4ae6** (unchanged; rafiki's `/usr/lib/magvault/magvault-helper` matches)
- rafiki: the old pair (6d5929d5… / 84ddbcf3…) was backed up to `~/mvclient-bin/old-20261202-prec044c85/`. The new pair was copied elever → rafiki host to host with scp, and the hashes match on both hosts. There were no magvault processes or screen sessions on rafiki, so none needed restarting.
- Slice 3 is documented in `docs/phase2.md` ("Slice 3: Producer key and Job card").

## Setup
- serve was active on elever.
- **Client key label: `rafiki`.** It comes from the server's forced command in `/home/magvaultclient/.ssh/authorized_keys`: `restrict,command="/usr/local/bin/magvault gate --spool … --results … --client rafiki" ssh-ed25519 <key> magvault-dit-rafiki`. The key file on rafiki is `/home/rafiki/.ssh/magvault_dit-rafiki`. The client config has no label field. (The earlier "by rafiki@rafiki" in project logs is user@host, not the key label.)
- Test projects used: **S2RetestReal** (real, 25 fps, created by the producer in the previous round). Others were only read.

## 1. Normal key (before `producer_keys` was set)
```
$ magvault jobcard
this key: operator (the Job card is read-only)
RealTest  frame rate  25 fps · resolution  any · GOP         any
RetestTemp (T)  frame rate  25 fps · resolution  any · GOP         any
S2CliApproved2  frame rate  50 fps · resolution  HD · GOP         any
S2CliRenamed  frame rate  25 fps · resolution  HD · GOP         any
S2RetestApproved … S2RetestReal … S2TuiApproved … S2TuiReal …   (25 fps, any, any)
CtrlCTemp (T)  frame rate  25 fps · resolution  any · GOP         any
[rc=0]
$ magvault jobcard S2RetestReal
Job card  S2RetestReal
  frame rate  25 fps
  resolution  any
  GOP         any
this key: operator (the Job card is read-only)
[rc=0]
$ magvault jobcard S2RetestReal --require-resolution HD
error: error: the key rafiki is not a producer key; the Job card is read-only for it
[rc=1]
$ magvault jobcard S2RetestReal --require-fps 25 --require-gop intra
error: error: the key rafiki is not a producer key; the Job card is read-only for it
[rc=1]
```
- `role.cache` held `operator`.
- **TUI** (pty bot on rafiki, dashboard `j`, S2RetestReal selected, `e`): the status line read `This key: read-only (a producer key may change the Job card)`, and a popup said `Only a producer key can change the Job card. This key is read-only for it.  any key closes`. Nothing was written. **PASS.**

## 2. Producer key
On elever, as root (so owner and mode were kept), I appended one line to `/home/magvault/config/magvault.conf`. Before the edit the file was identical to the backup copy (`cmp` clean, sha256 812fcd83…). Its mode is `-rw-r--r-- magvault:magvault-producer`; the group was set by the Slice 2 setup, not changed now.

The exact line, now at the end of the file:
```
producer_keys: rafiki
```
- Diff against the backup: `9a10 > producer_keys: rafiki`. The file's sha256 is now a1068e6c…31e2.
- After a ~6 s wait, the server had published `<results>/producers.txt` (`rafiki`, `-rw-r----- magvault:magvault-spool`). **There was no serve restart.**
- On rafiki:
  ```
  $ magvault jobcard S2RetestReal
  Job card  S2RetestReal
    frame rate  25 fps
    resolution  any
    GOP         any
  this key: producer (may change the Job card of an open project)
  ```
  `role.cache` now holds `producer`. **PASS.**

## 3. Edits (as the producer key `rafiki`)
- **CLI:** (20:52:33Z)
  ```
  $ magvault jobcard S2RetestReal --require-resolution HD
  S2RetestReal now requires 25 fps · HD
  [rc=0]
  ```
  The frame rate was kept, as documented.
- **TUI** (`j`, S2RetestReal, `e`, down ×2 to GOP, → to "intra", Enter) (20:55:34Z): the form showed `Frame rate ◀ 25 fps ▶ / Resolution ◀ HD ▶ / GOP ◀ intra ▶`. The answer read `S2RetestReal now requires 25 fps · HD · intra`. The Job card then showed GOP `intra`. **PASS.**
- Refusals, as extra checks:
  ```
  $ magvault jobcard S2RetestReal --require-fps 25 --require-resolution HD --require-gop intra --notes x
  error: unknown option --notes for `jobcard` (see `magvault jobcard --help`)      [rc=1]
  $ magvault jobcard NoSuchProject --require-resolution HD
  error: no open project "NoSuchProject" known to this client (see `magvault jobcard`)   [rc=1]
  $ magvault jobcard CtrlCTemp --require-resolution HD
  error: CtrlCTemp (T) is a local temp project (not on the server yet); change it with `magvault projects edit`   [rc=1]
  ```

## 4. Logging
Server daily log:
```
2026-12-02T20:52:33Z  INFO   project   Job card by client key rafiki: S2RetestReal now requires 25 fps · HD
2026-12-02T20:55:34Z  INFO   project   Job card by client key rafiki: S2RetestReal now requires 25 fps · HD · intra
```
Project log (`magvault project-log S2RetestReal`):
```
2026-12-02T20:52:33Z  INFO   Requirements changed from 25 fps to 25 fps · HD by client key rafiki; later ingests are checked against them, old mags are not rewritten
2026-12-02T20:55:34Z  INFO   Requirements changed from 25 fps · HD to 25 fps · HD · intra by client key rafiki; later ingests are checked against them, old mags are not rewritten
```
Client log: `20:52:33Z INFO project Job card of S2RetestReal: S2RetestReal now requires 25 fps · HD` and `20:55:34Z INFO project Job card: S2RetestReal now requires 25 fps · HD · intra`. **PASS.**

The request and result files are in `.clients/rafiki/jobcard/` (empty afterwards) and `.results/rafiki/jobcard-<id>.result` (`-rw-r----- magvault:magvault-spool`).

## 5. Regression
- `cargo test` (as magvault): `test result: ok. 94 passed; 0 failed` (plus 0 in the helper). **PASS.**
- `tests/e2e-phase1.sh` as root, from a fresh clone at c044c85 (`/wildraid/mvtest-20261202/repo7`): **115 ok, 0 FAIL, "ALL PHASE 1 E2E CHECKS PASSED"**, 9m48.7s, rc 0 (`TUI Prepare drives: master /dev/loop9, slave /dev/loop90`). Afterwards the loops matched `losetup -a` from before, there were no `/media` mounts, and `allow-loop-devices` was gone. **PASS.** The unit-test and e2e counts match what the doc says (94, 115).

## Surprises
1. **Doubled prefix:** a refused edit prints `error: error: the key rafiki is not a producer key; …`. This is cosmetic.
2. **Refusals of a normal key are not in any log.** The gate refuses at once and writes nothing, so neither the server log nor the client log has a line for the two refused attempts in step 1. The doc says refusals are logged as `WARN project Job card by client key … refused: …`; that holds for serve-side refusals, not for the gate's own refusal.
3. **Different TUI and CLI client log lines:** the CLI logs `Job card of S2RetestReal: …`, the TUI logs `Job card: …` (no project name before the colon).
4. `magvault jobcard --notes` is rejected with `unknown option`, which matches the doc: only requirements are changeable.
5. A TUI session had to be driven with the newer pty driver, because the older one on rafiki lacks `dumpfile`. This is driver-only.

## State changes and leftovers
- **elever:**
  - **`/home/magvault/config/magvault.conf` has a new last line `producer_keys: rafiki`. It was left in place, as requested.** The original is in `backup-20261202-prec044c85/config/magvault.conf`.
  - `<results>/producers.txt` holds `rafiki`.
  - New binary and helper are installed; serve was restarted.
  - Backup `/home/magvault/backup-20261202-prec044c85/` and snapshot `wildraid/magvault/db@pre-c044c85`.
  - Live DB: S2RetestReal now requires 25 fps · HD · intra (two project-log lines). No other project was changed.
  - Scratch in `/wildraid/mvtest-20261202/`: `repo7` and `s3-*` logs and scripts.
- **rafiki:**
  - new client binary and helper in `~/mvclient-bin/`, with the old pair in `old-20261202-prec044c85/`;
  - `~/mvclient/config/role.cache` (now `producer`);
  - `~/mvtest-20261202/s3/` (driver, scripts, screen dumps).
  - No sync, USB or card action.
- Not touched: zmag, the OS disks, the recovery partition, TESTSET1, the A039 card and any real card. No media went through the test box, and no secret was printed or put in argv.
