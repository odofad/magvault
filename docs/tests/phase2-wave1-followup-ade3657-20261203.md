# Wave 1 follow-up retest: unmounted set-drive guard at ade3657

- **Date:** 2026-12-03, about 13:40–14:10 SAST (UTC+2). Log lines are quoted in UTC (`Z`).
- **Tester:** Grok Bot (executor), for Wium (t241u; t242u allowed committing this report).
- **Host:** elever (the "courage" in the brief). rafiki's binaries were updated too.
- **Scope:** no code changes.
- **Result: NOT GREEN.** Two findings, both caused by the helper trusting a stale `lsblk`/udev label:
  1. the loop-device script's "blank" step is refused (exit 1) when run as given;
  2. the new automated check fails in `tests/run.sh full`.

## Summary

| Item | Result |
|---|---|
| 1 Pull main, tip ade3657 | PASS |
| 1 Backup + ZFS snapshot | PASS |
| 1 Build, install, sha256 match, serve restart | PASS |
| 1 rafiki updated host to host, with backups and sha256 | PASS |
| 2 `-W1TEST_M`, `W1TEST_M`, `FIELD-A_S` refused, label unchanged (script as given) | PASS (exit 1 and label unchanged each time), but see message note below |
| 2 `blank` exits 0 and ends up mounted as FIELD-X_M (script as given) | **FAIL**: exit 1 (reproduced twice) |
| 2 Diagnostic with `udevadm settle` after mkfs | PASS: the blank one exits 0 and is mounted as FIELD-X_M |
| 2 Cleanup (allow-loop-devices removed, no loops or mounts left) | PASS, after one manual cleanup |
| 3 Real USB refusal of `-W1TEST_M` | SKIPPED, as instructed (no free stick) |
| 4 `tests/run.sh full` as root | **FAIL**: Phase 1 e2e, the new check, stops on `-W1TEST_M` |

## 1. Pull, build, install

- **Pull:** as magvault, `git pull --ff-only` reached HEAD `ade3657a6088d9585d30778a961e89dac47b72cd` ("Keep the helper's format guard broad and read labels from the device").
  - Since 1164b02 the change is 4 files: `src/bin/magvault-helper.rs`, `src/shared/rules.rs`, `tests/e2e-phase1.sh`, and the previous report in `docs/tests/`.
  - The untracked `docs/test-report-wave1-hw.md` is still in the checkout and was left alone.
- **Backup:** `/home/magvault/backup-20261203-preade3657/`. It holds the 1164b02 `magvault` and `magvault-helper`, the config, /etc/magvault, the encoders, `magvault.sqlite`, and the id, usr-lib and sudoers listings. It also holds the two test logs named at the end.
- **Snapshot:** `wildraid/magvault/db@pre-ade3657`.
- **Build:** `cargo build --release` finished in 23.43 s, with no warnings or errors.
- **Install** (same as the Wave 1 retest), sha256 identical to the build output:
  - `/usr/local/bin/magvault`: `70925885229a43677c20b33d74b0818c41ba9bbeb95126d5016d56552ba60523`
  - `/usr/lib/magvault/magvault-helper`: `3869a530cd20c6c01cce10cf66852561b1258b550c5f041f1b7bfe0fedb3048c`
  - Before this round they were `3fb879a7…` and `56799a73…` (1164b02).
- **Installed helper path:** the brief's `H=/usr/local/lib/magvault/magvault-helper` does not exist here. The real path is `/usr/lib/magvault/magvault-helper`, and I used it for `H`.
- **serve:** restarted at 11:40:57Z (13:40:57 SAST). Log: `encoder: GPU (default-320p-gpu on /dev/dri/renderD128)` and `serve started (client commits)`. `encoder status` says the queue is running. serve was still alive at the end (`alive … idle`).
- **rafiki** (no git or cargo, so copied host to host from elever, as in the Wave 1 retest):
  - Backups are in `~/mvclient-bin/old-20261203-preade3657/`: `magvault.1164b02` (`3fb879a7…`), `magvault-helper.1164b02` (`56799a73…`) and `usr-lib-magvault-helper.1164b02` (`56799a73…`).
  - New files: `~/mvclient-bin/magvault` = `70925885…`; `~/mvclient-bin/magvault-helper` and `/usr/lib/magvault/magvault-helper` = `3869a530…`. These match elever.
  - The first install attempt was interrupted before any file was replaced. I checked rafiki, found it unchanged, and re-ran the install.

## 2. Loop-device script (as root on elever)

I ran the script verbatim except for `H=/usr/lib/magvault/magvault-helper`. All output is as captured.

**Run 1, as given.** ssh gives stdout and stderr separate channels, so the helper's messages were shifted against the `[label]` lines. I re-ran with stderr merged on the remote side to get the true order (run 2).

**Run 2, as given, ordered output (the same result as run 1):**

```
magvault-helper: drive is a field set drive (-W1TEST_M) that is not mounted; mount it first (Prepare never formats an unmounted set drive)
[-W1TEST_M] exit=1 label=-W1TEST_M dev=/dev/loop6
magvault-helper: drive is a field set drive (W1TEST_M) that is not mounted; mount it first (Prepare never formats an unmounted set drive)
[W1TEST_M] exit=1 label=W1TEST_M dev=/dev/loop6
magvault-helper: drive is a field set drive (W1TEST_M) that is not mounted; mount it first (Prepare never formats an unmounted set drive)
[FIELD-A_S] exit=1 label=FIELD-A_S dev=/dev/loop6
magvault-helper: drive is a field set drive (FIELD-A_S) that is not mounted; mount it first (Prepare never formats an unmounted set drive)
[blank] exit=1 dev=/dev/loop6
== mount check before umount
umount: /media/root/FIELD-X_M: no mount point specified.
rmdir: failed to remove '/media/root/FIELD-X_M': No such file or directory
```

**Findings from the as-given runs:**
- `-W1TEST_M`, `W1TEST_M`, `FIELD-A_S`: exit 1 and label unchanged each time. These meet the expected result.
- **Wrong label in the message:** each message after the first names the previous iteration's label. The `FIELD-A_S` run says `(W1TEST_M)`, and the blank loop says `(FIELD-A_S)`.
  - Cause: the loop device is reused as /dev/loop6 and udev still holds the previous label.
  - In `fs_labels` (`src/bin/magvault-helper.rs:127-145`) the `lsblk` (udev) results are listed first and joined with the `blkid -p` results. The first match wins, so a stale udev label is the one quoted.
- **[blank] FAIL:** the blank loop is refused (exit 1, "field set drive (FIELD-A_S)") although it has no filesystem.
  - `blkid -p` correctly reports nothing, and the refusal comes only from the stale udev label of the previous loop.
  - Nothing was formatted, nothing was mounted, and the script's own `umount /media/root/FIELD-X_M` therefore had nothing to do.
- **Mount path:** the script's `/media/root/FIELD-X_M` is wrong for this setup. Under `sudo`, the helper mounts under `SUDO_USER`, so the mount point is `/media/elever/FIELD-X_M`. This matters only if the blank step succeeds.

**Diagnostic A, labelled as such: the script with `udevadm settle` after mkfs only.**

```
magvault-helper: drive is a field set drive (-W1TEST_M) that is not mounted; mount it first (Prepare never formats an unmounted set drive)
[-W1TEST_M] exit=1 label=-W1TEST_M dev=/dev/loop6
magvault-helper: drive is a field set drive (W1TEST_M) that is not mounted; mount it first (Prepare never formats an unmounted set drive)
[W1TEST_M] exit=1 label=W1TEST_M dev=/dev/loop6
magvault-helper: drive is a field set drive (FIELD-A_S) that is not mounted; mount it first (Prepare never formats an unmounted set drive)
[FIELD-A_S] exit=1 label=FIELD-A_S dev=/dev/loop6
/media/elever/FIELD-X_M
[blank] exit=0 dev=/dev/loop6
== mount check before umount
FIELD-X_M
umount: /media/root/FIELD-X_M: no mount point specified.
rmdir: failed to remove '/media/root/FIELD-X_M': No such file or directory
```

- All messages now name the right label, and blank exits 0. The blank drive was mounted at `/media/elever/FIELD-X_M` with label FIELD-X_M.
- The script's umount path was wrong, so the mount was left behind (see the cleanup below).

**Diagnostic B, labelled as such: `udevadm settle` after mkfs and again after `losetup -d`, and with the umount path corrected to `/media/elever/FIELD-X_M`.**

```
[-W1TEST_M] exit=1 label=-W1TEST_M dev=/dev/loop6   (message names -W1TEST_M)
[W1TEST_M] exit=1 label=W1TEST_M dev=/dev/loop6     (message names W1TEST_M)
[FIELD-A_S] exit=1 label=FIELD-A_S dev=/dev/loop6   (message names FIELD-A_S)
/media/elever/FIELD-X_M
[blank] exit=0 dev=/dev/loop6
== mount check before umount
/media/elever/FIELD-X_M /dev/loop6 ext4 rw,nosuid,nodev,noexec,relatime
FIELD-X_M
umount rc=0
```

- **Conclusion:** the guard works when udev is current. When it is not, a stale udev label makes the guard refuse a blank drive and name the wrong label. It never formats a drive wrongly in these runs, so the failure is on the safe side.
- **Real-world relevance:** a loop device keeps its udev entry when it is detached and reused. A real USB drive's entry is removed on unplug, so I expect this to hit real hardware less, but I did not test it. That test was not possible (see item 3).

**Cleanup, PASS after one manual step:**
- During Diagnostic A, a diagnostic run mounted FIELD-X_M and the script's wrong umount path left it mounted on loop6, which the next run then found "in use". I unmounted `/media/elever/FIELD-X_M`, removed the folder and the stale (deleted) loop, and re-ran Diagnostic B cleanly.
- Final state: no loop devices other than the snap ones, nothing under `/media/elever` or `/media/root`, no `FIELD-X_M` or `W1TEST` mount, no `/tmp/g.img`, and `/etc/magvault/allow-loop-devices` is removed (only `config-dir` is left).

## 3. Real-USB refusal of `-W1TEST_M`: SKIPPED

As instructed. The only test USB drives on rafiki are the RETEST1 set (W627QYFM and W6240NGS), a valid prepared set. No free stick was available, and relabelling them is out of scope. Both drives were left untouched.

## 4. `tests/run.sh full` as root: FAIL

- **Toolchain:** the first attempts failed before any test ran. elever's toolchain had no `rustfmt` or `clippy` components, so the runner's first two steps could not start. I ran `rustup component add rustfmt clippy` as magvault. This is a toolchain addition, not a code change, and it gives rustfmt 1.11.0, clippy 0.1.100 and rustc 1.100.1.
- **Run:** 11:44:23Z to 11:57:35Z (13:44:23 to 13:57:35 SAST), 13 min 12 s, with `CARGO_HOME` and `RUSTUP_HOME` pointing at magvault's.

| Step | Result |
|---|---|
| rustfmt | pass |
| clippy `-D warnings` | pass |
| unit tests | `test result: ok. 127 passed; 0 failed` and `ok. 5 passed; 0 failed` (two other test binaries have 0 tests) |
| Phase 0 e2e | `ALL E2E CHECKS PASSED` |
| behaviour recording | `contract: observable behaviour unchanged` |
| compliance | `compliance: no count above the baseline (25 measures)` |
| **Phase 1 e2e** | **FAIL** |

- `tests/run.sh` printed only: `FAIL unmounted set-like drive -W1TEST_M not formatted: expected: field set drive (-W1TEST_M) that is not mounted`, then `[exit=1]`.
- **The new automated check** is the loop in `tests/e2e-phase1.sh` (about line 1096, added in ade3657), run in the "root: Prepare and Clean on loop devices" section. Its lines are named `unmounted set-like drive <label> not formatted`, for the labels `W1TEST_M`, `-W1TEST_M` and `FIELD-A_S`, in that order.
- I re-ran `tests/e2e-phase1.sh` directly with full output (11:57:59Z to 12:05:44Z, 7 min 45 s to the failure). The same failure came up, so it is reproducible. Its last lines were:

```
== root: Prepare and Clean on loop devices (real ext4 field set)
  ok  master: ext4, mounted at /media/elever/FIELD-L_M, set size 64 MiB
  ok  a master without its slave is 'master only · slave not prepared', not 'master + slave'
  ok  smaller slave refused
  ok  unmounted set-like drive W1TEST_M not formatted
magvault-helper: drive is a field set drive (W1TEST_M) that is not mounted; mount it first (Prepare never formats an unmounted set drive)
  FAIL unmounted set-like drive -W1TEST_M not formatted: expected: field set drive (-W1TEST_M) that is not mounted
```

- The helper correctly refused to format the drive. The test fails because the message names the stale label `W1TEST_M` from the previous loop iteration, not `-W1TEST_M`. This is the same stale-udev behaviour as in item 2.
- The script stops at the first failure, so `FIELD-A_S` and the Phase 1 e2e sections after it did not run. So there is **no green `tests/run.sh full`** on this host.
- **Test cleanliness:** the failed run left no loops or mounts, and `allow-loop-devices` was gone.
- **Ownership:** running as root left root-owned files in `target/`. I ran `chown -R magvault:magvault target Cargo.lock` afterwards, and no root-owned files remain in the repo.
- The full logs are saved in the backup folder as `run-full-t241.log` and `e2e-phase1-t241.log`.

## Possible fixes (observations, not applied)

- In `fs_labels`, put the `blkid -p` results (the device's own superblock) before the `lsblk`/udev ones. The refusal message then names the real label, and a blank drive is not refused for a stale entry.
- Alternatively, run `udevadm settle` first.
- The test's `mkfs.ext4` loop could also `udevadm settle`. That would hide the helper's weakness in the test, so I would not rely on it alone.
- The loop-device script's `umount /media/root/…` path should be `/media/$SUDO_USER/…`.

## Deviations and notes

- `H` is `/usr/lib/magvault/magvault-helper`, not `/usr/local/lib/...`.
- The blank step's mount point is `/media/elever/FIELD-X_M`, not `/media/root/FIELD-X_M`.
- The loop-device script was run three times (as given, as given with ordered output, and with `udevadm settle`), plus a clean rerun of Diagnostic B after a manual cleanup.
- `rustfmt` and `clippy` were added to magvault's rustup toolchain.
- rafiki was updated host to host (no git or cargo there).
- No passwords were put in argv. No password leak check was needed in this round.

## State at the end

- elever HEAD is ade3657 and serve is active on the GPU.
- Installed hashes are as listed in item 1 on both hosts.
- rafiki's RETEST1 set was not touched.
- This report is also kept uncommitted at `/home/magvault/magvault/docs/test-report-wave1-followup.md`.
- Rollback: `/home/magvault/backup-20261203-preade3657/` and `wildraid/magvault/db@pre-ade3657`.
