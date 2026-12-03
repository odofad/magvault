# Wave 1 follow-up retest: unmounted set-drive guard fix at eb51722

- **Date:** 2026-12-03, about 14:25–15:05 SAST (UTC+2). Log lines are quoted in UTC (`Z`).
- **Tester:** Grok Bot (executor), for Wium (t243u).
- **Host:** elever. rafiki's binaries were updated too.
- **Scope:** no code changes, and Wave 2 was not started.
- **Result: PASS.** All items pass: the verbatim script gives the expected result on every run, and `tests/run.sh full` is green.

## Summary

| Item | Result |
|---|---|
| 1 Pull main, tip eb51722 | PASS |
| 1 Backup, ZFS snapshot | PASS |
| 1 Build, install, sha256 match, serve restart | PASS |
| 1 rafiki updated host to host, with backups and sha256 | PASS |
| 2 Wium's script verbatim (no settle): three refusals naming their own labels | PASS (run 1 of 3) |
| 2 `blank` exits 0, mounted under `/media/<sudo-user>/FIELD-X_M`, then cleaned up | PASS |
| 2 Consistency: two further runs, same result | PASS (3 of 3 identical) |
| 2 Cleanup verified (no loops, mounts, g.img, allow-loop-devices) | PASS |
| 3 `tests/run.sh full` as root | PASS, `ALL FULL CHECKS PASSED in 986 s` |
| 3 The two new e2e lines, quoted below | PASS |

## 1. Pull, build, install

- **Pull:** as magvault, `git pull --ff-only` reached HEAD `eb517223198d93d648442dc8e4d3c49b9e172ca2` ("Judge an unmounted drive by blkid -p alone in the helper's format guard").
  - Since ade3657 the change is 4 files: `src/bin/magvault-helper.rs` (51 lines), `src/shared/rules.rs` (+52), `tests/e2e-phase1.sh` (22 lines changed) and the previous report in `docs/tests/`.
  - The two untracked report copies in `docs/` were left alone.
- **Backup:** `/home/magvault/backup-20261203-preeb51722/`. It holds the ade3657 `magvault` and `magvault-helper`, the config, /etc/magvault, the encoders, `magvault.sqlite`, and the id, usr-lib and sudoers listings. It also holds the two test logs named at the end.
- **Snapshot:** `wildraid/magvault/db@pre-eb51722`.
- **Install,** the same way as before; the sha256 of both files is identical to the build output:
  - `/usr/local/bin/magvault`: `bbf56bcaa71a10c5a53786a31778309778e9363d051cdfeda7dba17f1af83629`
  - `/usr/lib/magvault/magvault-helper`: `87ea0f3702401669eac8b00ea8a3d3d66c00d3ccb108b6041d10efcd074931cd`
  - Before this round they were `70925885…` and `3869a530…` (ade3657).
- **serve:** restarted at 12:27:22Z (14:27:22 SAST). It logged `encoder: GPU (default-320p-gpu on /dev/dri/renderD128)` and was still alive at the end (`alive … idle`).
- **rafiki** (no git or cargo there, so copied host to host from elever, as before):
  - Backups are in `~/mvclient-bin/old-20261203-preeb51722/`: `magvault.ade3657` (`70925885…`), `magvault-helper.ade3657` (`3869a530…`) and `usr-lib-magvault-helper.ade3657` (`3869a530…`).
  - New files: `~/mvclient-bin/magvault` = `bbf56bca…`; `~/mvclient-bin/magvault-helper` and `/usr/lib/magvault/magvault-helper` = `87ea0f37…`. These match elever.

## 2. Wium's loop-device script, verbatim

- I ran the script body unchanged, in `sudo bash -c '…'` as the elever user. The harness only supplied the sudo password on stdin and merged stderr, so no password was in argv.
- Running it as the elever user (not as root) matters: that is why the mount point is under `/media/elever`.
- **Output, run 1:**

```
magvault-helper: drive is a field set drive (W1TEST_M) that is not mounted; mount it first (Prepare never formats an unmounted set drive)
[W1TEST_M] exit=1
magvault-helper: drive is a field set drive (-W1TEST_M) that is not mounted; mount it first (Prepare never formats an unmounted set drive)
[-W1TEST_M] exit=1
magvault-helper: drive is a field set drive (FIELD-A_S) that is not mounted; mount it first (Prepare never formats an unmounted set drive)
[FIELD-A_S] exit=1
[blank] exit=0 at /media/elever/FIELD-X_M
```

- Each labelled drive exits 1 and the refusal names its own label. The blank drive exits 0, mounted at `/media/elever/FIELD-X_M`. The script's `umount` and `rmdir` of that path then succeeded.
- **Consistency:** the script passed on its first run, but I ran it two more times. Runs 2 and 3 gave identical output. In the ade3657 retest the same script failed twice on the blank step, so this is the fix working.
- **Cleanup check, after each run:** no loop devices other than the snap ones, nothing mounted with FIELD or W1TEST, no `/tmp/g.img`, no `/media/root`, an empty `/media/elever`, and `/etc/magvault` holding only `config-dir` (so `allow-loop-devices` is gone).
- **Harness slip (no effect):** my first attempt at running the script failed because I piped the sudo password into `bash -s` as its first line, and the remote shell tried to run it as a command. Every step failed harmlessly (all permission errors; nothing was created or removed), and the password was not in any argv. The password text appeared once in my own tool output, which was redacted, and in no logs. I fixed the harness and re-ran.

## 3. `tests/run.sh full` as root

- **Run:** 12:28:54Z to 12:45:20Z (14:28:54 to 14:45:20 SAST), `ALL FULL CHECKS PASSED in 986 s`. I ran it with magvault's CARGO_HOME and RUSTUP_HOME; rustfmt and clippy were already installed from the previous round.
- Per-section counts and durations:

| Section | Result | Duration |
|---|---|---|
| rustfmt | pass | 1 s |
| clippy `-D warnings` | pass | 2 s |
| unit tests | `test result: ok. 128 passed; 0 failed` and `ok. 6 passed; 0 failed` (two other test binaries have 0 tests); was 127 and 5 at ade3657 | 9 s |
| Phase 0 e2e | `ALL E2E CHECKS PASSED` | 222 s |
| behaviour recording | `contract: observable behaviour unchanged` | 68 s |
| compliance | `compliance: no count above the baseline (25 measures)` | 2 s |
| Phase 1 e2e | `ALL PHASE 1 E2E CHECKS PASSED` | 682 s |

- `tests/run.sh` prints only the last line of the Phase 1 e2e, so I ran `tests/e2e-phase1.sh` once more with full output (12:45:39Z to 12:56:59Z, 11 min 20 s). It printed 138 `ok` lines, 0 `FAIL` lines, and `ALL PHASE 1 E2E CHECKS PASSED`. The new lines, in the "root: Prepare and Clean on loop devices (real ext4 field set)" section:

```
12:53:23    ok  unmounted set-like drive W1TEST_M not formatted
12:53:23    ok  unmounted set-like drive -W1TEST_M not formatted
12:53:23    ok  unmounted set-like drive FIELD-A_S not formatted
12:53:23    ok  a reused blank drive formats while udev still records its old set-like label
```

- **Ownership:** running as root left 1786 root-owned files in `target/`. I ran `chown -R magvault:magvault target Cargo.lock` afterwards, and no root-owned files remain in the repo.
- The full logs are saved in the backup folder as `run-full-t243.log` and `e2e-phase1-t243.log`.

## Unexpected messages

None from the product. The only unexpected output was my harness slip described in item 2.

## Deviations and notes

- rafiki was updated by copying the binaries host to host (no git or cargo there).
- Not done: the real-USB check of `-W1TEST_M`. It was not part of this request, and the RETEST1 drives (W627QYFM, W6240NGS) on rafiki were not touched.
- No passwords were put in argv. No password leak check was needed in this round.

## State at the end

- elever HEAD is eb51722 and serve is active on the GPU.
- Installed hashes on both hosts are as listed in item 1.
- No loops, test mounts, `g.img` or `allow-loop-devices` are left.
- Rollback: `/home/magvault/backup-20261203-preeb51722/` and `wildraid/magvault/db@pre-eb51722`.
