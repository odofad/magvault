# Zmag manager recheck on elever (`31dd6bb`), 2026-12-09

- **Status:** **BLOCKED at step 2.** `zpool create` refused a raidz of mixed drive sizes. Retest after the fixes listed below.
- **Date:** 2026-12-09. First attempt about 23:20–23:30 SAST, resumed 23:37–23:42 SAST (21:20–21:42 UTC). Times are SAST (UTC+2) unless marked `Z`, which is UTC.
- **Tester:** Grok Bot (executor), for Wium.
- **Host:** elever, server only (rafiki not involved).
- **Scope:** test report only, no code changes, docs-only commit.
- **Rules kept:** `sshd_config` and `~magvaultclient/.ssh/authorized_keys` unchanged; wildraid never touched; the old pool `zmag` never imported and `zpool import -a` never run; the magvault sudo password only entered into the TUI password popup, never printed, logged or written to a file or this report.

## Result

| Step | Result |
|---|---|
| 0 Backup and deploy `31dd6bb` | **PASS** (backup and snapshot reused from the first attempt) |
| 1 Drives: four raw spares | **PASS** |
| 2 Create `zmag-02` (`n`) | **FAIL** (blocking): `zpool create` refused, "raidz contains devices of different sizes" |
| 3 Auto-backup (`a`) | **NOT RUN** |
| 4 Destroy the test zmag | **NOT RUN** (nothing was created) |

## 0. Backup and deploy — PASS

- **Backup reused:** `/home/magvault/backup-20261210-pre31dd6bb/` (integrity ok), made in the first attempt. **Snapshot reused:** `wildraid/magvault/db@pre-31dd6bb`. Nothing was installed between the backup and this deploy.
- As magvault: `git pull` in `/home/magvault/magvault` put HEAD at **`31dd6bb`** (`docs: zmag setup notes from the hardware check`). The three new commits `8175b8c helper: zmags by /dev/disk/by-id, not sdX`, `d3751eb zmag: show what a zmag can hold, not the raw pool size` and `31dd6bb` are on main.
- `cargo build --release` finished. Both binaries installed (root:root, 0755); `magvault-serve` restarted and is active.

| Binary | sha256 |
|---|---|
| `/usr/local/bin/magvault` | `cc35343d6b2867ef240291a1cb0ebcd43b603d8e87dbad0f8b6d625d5309576c` |
| `/usr/lib/magvault/magvault-helper` | `a406c3294ae02db18463cac5fc576628c28747867f443f2d3867cff7ad5d7bb0` |

- `/proc/<serve pid>/exe` sha256 equals the installed `magvault`.
- `sudo passwd -S magvault` = `P`; `sudo -l -U magvault` lists `(root) /usr/lib/magvault/magvault-helper`.
- Today's log has no `zmags not read`.

## 1. Drives — PASS

Device names changed since the last check: Z1X6PD0V is now `sdk`, ZC20L2LA is `sdl`, and 314AKTRKFWCC is `sdn`. The retired Z1X5EYHG was physically removed and is not connected. Go by serial or wwn, not by sdX.

| Drive in this test (sdX at test time) | Serial | Model | WWN / by-id | Raw (no partitions, no signature) |
|---|---|---|---|---|
| sdk | Z1X6PD0V | ST2000NM0033-9ZM (2 TB) | `wwn-0x5000c50090a46e0d` | yes |
| sdl | ZC20L2LA | ST2000NM0055-1V4 (2 TB) | `wwn-0x5000c500a27ffad0` | yes |
| sdm (also sdo, second path) | P9HLH5VW | HGST HUS724030ALS640 (3 TB, SAS, dual-ported) | `wwn-0x5000cca05859fccc` (points to sdm) | yes, after the approved prep |
| sdn | 314AKTRKFWCC | TOSHIBA MG04ACA2 (2 TB) | `wwn-0x5000039aabb80159` | yes |

- None of the four is in wildraid (wildraid members: P6G52P4N, P6G525DN, YFGBEVXA, YFGBEWPA) or in the old, unimported pool `zmag` (sdb–sde).

## 2. Create `zmag-02` (`n`) — FAIL

The TUI was started detached in tmux at 150x42; `z` opened the Zmag manager. `zmag-01` from the previous test shows "primary · not plugged in · last seen 2026-12-09", as expected.

![Zmag manager main view, zmag-01 not plugged in](assets/zmag-recheck-31dd6bb-20261209/cap-2.1-zmag-main.png)

([text capture](assets/zmag-recheck-31dd6bb-20261209/cap-2.1-zmag-main.txt))

`n`: the next free name is `zmag-02`, as expected. The raw-drive list has **five entries for four disks**: `sdo` is the second path of the same P9HLH5VW disk as `sdm` (see Finding 1).

![New zmag: drive list with sdm and sdo for the same disk](assets/zmag-recheck-31dd6bb-20261209/cap-2.2-new-zmag-n.png)

([text capture](assets/zmag-recheck-31dd6bb-20261209/cap-2.2-new-zmag-n.txt))

Marked `sdk`, `sdl`, `sdm`, `sdn` (not `sdo`), role **primary**. The Confirm pane shows "raidz1 · 4 drives · **about 5.8 TB usable**" and "[!] Drives sdk sdl sdm sdn will be erased."

![Confirm pane: four marked, primary, about 5.8 TB usable](assets/zmag-recheck-31dd6bb-20261209/cap-2.3-confirm.png)

([text capture](assets/zmag-recheck-31dd6bb-20261209/cap-2.3-confirm.txt))

Enter opened the sudo password popup. The password was pasted into the popup through a tmux buffer.

![Sudo password popup, empty input](assets/zmag-recheck-31dd6bb-20261209/cap-2.4-password-popup.png)

([text capture](assets/zmag-recheck-31dd6bb-20261209/cap-2.4-password-popup.txt))

### The refusal

About 11 s after Enter, the TUI showed a popup **"Create zmag-02 (primary) from sdk sdl sdm sdn did not run"**:

```text
  invalid vdev specification
  use '-f' to override the following errors:
  raidz contains devices of different sizes
  magvault-helper: zpool create -o ashift=12 -O recordsize=1M -O compression=lz4 -O atime=off
-O magvault:type=zmag -O magvault:role=primary -m /mnt/zmags/zmag-02 zmag-02 raidz1
/dev/disk/by-id/wwn-0x5000c50090a46e0d /dev/disk/by-id/wwn-0x5000c500a27ffad0
/dev/disk/by-id/wwn-0x5000cca05859fccc /dev/disk/by-id/wwn-0x5000039aabb80159 failed (exit
status: 1)
  /usr/lib/magvault/magvault-helper zmag-create did not run (sudo password not accepted, or
the helper refused; see the message above)
```

The status line at the bottom repeats: `Create zmag-02 (primary) from sdk sdl sdm sdn: /usr/lib/magvault/magvault-helper zmag-create did not run (sudo password not accepted, or the helper r…` (cut off at the screen edge).

- **Time:** magvault log `2026-12-09T21:41:03Z` = **23:41:03 SAST**.
- Log line: `WARN   zmag      Create zmag-02 (primary) from sdk sdl sdm sdn by magvault failed: /usr/lib/magvault/magvault-helper zmag-create did not run (sudo password not accepted, or the helper refused; see the message above)`
- **by-id paths:** the create command used all four drives as `/dev/disk/by-id/wwn-…` paths, never `/dev/sdX`. This looks like the `8175b8c` fix working, but **`zpool status -P zmag-02` can't confirm it because the pool was never created.**

![Create refused: raidz contains devices of different sizes](assets/zmag-recheck-31dd6bb-20261209/cap-2.5-created.png)

([text capture](assets/zmag-recheck-31dd6bb-20261209/cap-2.5-created.txt))

**After the refusal:** `zpool list` shows `wildraid` only. `wipefs -n` is empty on sdk, sdl, sdm, sdo and sdn, so nothing was written. The TUI was closed (Esc, q).

The rest of step 2 (pool status, the size comparison, captures at 150x42 and 120x36, pool health, SMART) and steps 3 and 4 were **NOT RUN**.

## Findings to fix

1. **Multipath: a dual-ported disk is listed twice.** The `n` pane listed the dual-ported SAS disk P9HLH5VW (`wwn-0x5000cca05859fccc`) twice, as `sdm` and `sdo`, both "3.0 TB, raw, unused". Nothing tells the operator these are the same disk, and nothing stops both from being marked as two of the four drives. (In this test only `sdm` was marked, through the by-id path for that wwn.) The second path has no by-id `wwn-` link of its own, since the link points to sdm.
2. **Mixed sizes: create fails, and the usable figure doesn't explain why.** The helper runs `zpool create` without `-f`, so ZFS refuses a raidz with 3 TB and 2 TB drives. The Confirm pane said "about 5.8 TB usable" with no hint that the drives would be sized to the smallest one or that ZFS would refuse the mix.
3. **The error message is misleading.** The popup's summary line and the status line say "(sudo password not accepted, or the helper refused)". The sudo password was accepted; `zpool create` itself refused. The real reason is only in ZFS's own text higher up in the popup.
4. **The error popup overlaps the drive list.** The popup covers "Pools already on the system … wildraid not a zmag, ignored" and part of the Confirm pane. The status line at the bottom is cut off at the screen edge.
5. **Contents pane size for zmag-01:** the not-plugged-in `zmag-01` shows "8.0 TB". It isn't connected, so this is likely a stored figure; `d3751eb` aimed at usable size. This wasn't part of the recheck and wasn't checked further.

## Design decisions by Wium (9 Dec 2026)

- **Multipath safety:** Magvault must be multipath safe. It should group paths by wwn and list each disk once. When a multipath device exists, it should prefer it (`dm-uuid-mpath` / `/dev/mapper`). It must never allow two paths to the same disk to be marked.
- **Mixed sizes:** follow the ZFS default and use the smallest drive's size instead of refusing. The usable-size figure should be worked out from the smallest drive.

## Test-environment changes on elever

- **Multipath blacklist (in place):** `/etc/multipath.conf` had only `defaults { user_friendly_names yes }`. This block was added, after checking with `multipathd show maps` and `/lib/udev/scsi_id` that the wwid of both sdm and sdo is `35000cca05859fccc`:

  ```text
  blacklist {
      wwid "35000cca05859fccc"
  }
  ```

  Then `multipath -f mpatha` and `multipathd reconfigure`. `multipathd show maps` is now empty. No other multipath setting or device was changed; both cables stay connected.
  - **Backup:** `/home/magvault/backup-20261210-pre31dd6bb/multipath.conf.pre-blacklist` (and the folder `/etc/multipath` as `etc-multipath.pre-blacklist`).
  - **To undo:** copy the backup back over `/etc/multipath.conf`, then run `multipathd reconfigure` (or `multipath`), and mpatha is built again. Wium is considering whether to keep multipath instead; left unchanged pending his decision.
- **P9HLH5VW wiped (approved by Wium):** it had been claimed by multipathd as `mpatha`, with `mpatha-part1` holding ext4 (GPT partition table). `mpatha` was not mounted or in use. After the blacklist, `wipefs -a` ran on `/dev/disk/by-id/wwn-0x5000cca05859fccc-part1` (ext4) and then on `/dev/disk/by-id/wwn-0x5000cca05859fccc` (GPT at both ends, protective MBR). `wipefs -n` is empty on both sdm and sdo, with no partition table and no partitions on either. No wipefs backup of the signatures was kept.
- **Previous drive Z1X5EYHG retired:** SMART **FAILED** (16,205 reallocated sectors, 9 pending sectors, failure expected within 24 h). It was physically removed.
- `/etc/sudoers.d/magvault-zmag` and the magvault test password are left in place, as before.

## Retest needs

1. Code fixes for Findings 1–3, following the design decisions above (multipath-safe drive list, mixed sizes handled as in the ZFS default with the usable figure from the smallest drive, and an accurate refusal message).
2. Then rerun steps 0–4 of the recheck with the same four drives: **Z1X6PD0V, ZC20L2LA, 314AKTRKFWCC, P9HLH5VW**. The 3 TB drive will make the usable size the same as for four 2 TB drives; note that next to the size figures.

## Captures

Each screen grab is a PNG render of the tmux `capture-pane` text, with the `.txt` capture linked under it. They are in `docs/tests/assets/zmag-recheck-31dd6bb-20261209/`. The password popup shows an empty input. No passwords or tokens are in this report or the captures.
