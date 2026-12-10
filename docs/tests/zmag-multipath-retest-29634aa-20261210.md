# Zmag manager multipath retest on elever (`29634aa`), 2026-12-10

Follow-up to the [29634aa retest](zmag-retest-29634aa-20261210.md), which had the HGST blacklisted from multipath. Requested by Wium (t398u): "remove the black list and retest multipath".

- **Date:** 2026-12-10, 11:18–11:25 SAST (09:18–09:25 UTC). Times below are SAST with UTC (`Z`, as in the magvault log) in brackets.
- **Host:** elever, server only. The 29634aa build stayed installed (no redeploy, no code changes).
- **Rules kept:** sshd, `authorized_keys`, wildraid, the old pool `zmag`, the OS disks and the orphan mag folders untouched; no `zpool import`; the magvault password only entered into the TUI popup (checked absent from these files with `grep -F -f`).

## Result

| Step | Result |
|---|---|
| 1 Remove the multipath blacklist, reload, HGST shows as an mpath device with both paths | **PASS** |
| 2a Create-pane listing (one HGST row, mpath device and its two paths, mixed sizes, about 5.8 TB) | **PASS** |
| 2b Create: zpool uses the mpath by-id path, never a raw sdX member | **PASS** |
| 2c Size panes | **PASS** |
| 2d SMART panel for the HGST | **FAIL (refused, no data).** Clean refusal; this is the known limit, see Findings |
| 2e Destroy, mpath released or wiped cleanly, multipathd healthy | **PASS** |
| Auto-backup | Skipped as allowed |

**Device path zpool used for the HGST: `/dev/disk/by-id/dm-uuid-mpath-35000cca05859fccc`** (it resolves to `/dev/dm-1`, the `mpatha` map). It is the whole device, with no `-part1`.

## 1. Remove the blacklist — PASS

- Before: `/etc/multipath.conf` was `defaults { user_friendly_names yes }` plus `blacklist { wwid "35000cca05859fccc" }`. `/etc/multipath/` (`bindings`, `wwids`) was identical to the pre-blacklist backup. Those files were never changed by me, and they already held `mpatha 35000cca05859fccc`.
- Backups of the current files first, in `/home/magvault/backup-20261210-pre31dd6bb/`: `multipath.conf.pre-unblacklist` and the folder `etc-multipath.pre-unblacklist`.
- Restored `/etc/multipath.conf` from `multipath.conf.pre-blacklist`. Its sha256 is `fa2defca86d7b96a73344f4cdcf42162c5761f12d661677f2fed33ece607e570`, the same as the backup. It is back to the original three lines (`defaults { user_friendly_names yes }`).
- `multipathd reconfigure` at 11:18:50 SAST (09:18:50Z) → `ok`, then a udev change event for sdm and sdo. Nothing else was restarted. Log: `mpatha: addmap [0 5860533168 multipath 0 0 2 1 service-time 0 1 1 8:224 1 service-time 0 1 1 8:192 1]`.
- `multipath -ll`:

```text
mpatha (35000cca05859fccc) dm-1 HGST,HUS724030ALS640
size=2.7T features='0' hwhandler='0' wp=rw
|-+- policy='service-time 0' prio=1 status=active
| `- 3:0:12:0 sdo 8:224 active ready running
`-+- policy='service-time 0' prio=1 status=enabled
  `- 3:0:11:0 sdm 8:192 active ready running
```

Both paths (sdo and sdm) are active and ready. `/dev/disk/by-id/wwn-0x5000cca05859fccc`, `scsi-35000cca05859fccc` and `dm-uuid-mpath-35000cca05859fccc` now all point to `dm-1`; before, the wwn link pointed to sdm.

- **The other three spares are unaffected:** sdk (Z1X6PD0V), sdl (ZC20L2LA) and sdn (314AKTRKFWCC) have no multipath map, no holders, an empty `wipefs -n`, and `multipathd show paths` lists them as `undef` (not multipathed). wildraid still shows alone in `zpool list`. `/dev/mapper/mpatha` has an empty `wipefs -n`, so there is no data at risk.
- Log: [assets/zmag-multipath-retest-29634aa-20261210/mp-step1.txt](assets/zmag-multipath-retest-29634aa-20261210/mp-step1.txt).

## 2. Zmag manager

### 2a. Create-pane listing — PASS

`n` shows **four rows**: sdk, sdl, **`dm-1`** (HUS724030ALS640, 3.0 TB) with "**multipath (sdm sdo) (one disk)**" under it, and sdn. The next free name is **zmag-03**, because zmag-01 and zmag-02 are still stored as "not plugged in". After marking all four, the Confirm pane shows "raidz1 · 4 drives · **about 5.8 TB usable**", "**mixed sizes: each drive used at 2.0 TB**" and "[!] Drives sdk sdl dm-1 sdn will be erased."

![Create pane: four rows, multipath row](assets/zmag-multipath-retest-29634aa-20261210/mpcap-2.1-new-zmag-n.png)

![Confirm pane after marking four](assets/zmag-multipath-retest-29634aa-20261210/mpcap-2.2-confirm.png)

([text](assets/zmag-multipath-retest-29634aa-20261210/mpcap-2.1-new-zmag-n.txt), [text](assets/zmag-multipath-retest-29634aa-20261210/mpcap-2.2-confirm.txt), [popup](assets/zmag-multipath-retest-29634aa-20261210/mpcap-2.3-password-popup.txt))

### 2b. Create — PASS

Created in about 10 s: "zmag-03 created and mounted; serve lists it within a few seconds" at 11:19:44 SAST (09:19:44Z). Log: `Create zmag-03 (primary) from sdk sdl dm-1 sdn by magvault: …`.

`zpool create` (from `zpool history`) used the by-id paths for all four, with `-f` because the sizes differ:

```text
zpool create -f -o ashift=12 … -m /mnt/zmags/zmag-03 zmag-03 raidz1 /dev/disk/by-id/wwn-0x5000c50090a46e0d /dev/disk/by-id/wwn-0x5000c500a27ffad0 /dev/disk/by-id/dm-uuid-mpath-35000cca05859fccc /dev/disk/by-id/wwn-0x5000039aabb80159
```

`zpool status -P zmag-03`:

```text
        NAME                                                 STATE     READ WRITE CKSUM
        zmag-03                                              ONLINE       0     0     0
          raidz1-0                                           ONLINE       0     0     0
            /dev/disk/by-id/wwn-0x5000c50090a46e0d-part1     ONLINE       0     0     0
            /dev/disk/by-id/wwn-0x5000c500a27ffad0-part1     ONLINE       0     0     0
            /dev/disk/by-id/dm-uuid-mpath-35000cca05859fccc  ONLINE       0     0     0
            /dev/disk/by-id/wwn-0x5000039aabb80159-part1     ONLINE       0     0     0
```

No `/dev/sdX` anywhere (0 matches). For the HGST, ZFS used the whole multipath device without a partition (`zdb`: `path: '/dev/disk/by-id/dm-uuid-mpath-35000cca05859fccc'`, `whole_disk: 0`), so the label is on `mpatha` itself and there is no `-part1`. `lsblk` shows `zfs_member` / `zmag-03` under `mpatha` on both sdm and sdo. Both paths stayed active.

![Create result](assets/zmag-multipath-retest-29634aa-20261210/mpcap-2.4-result.png)

([text](assets/zmag-multipath-retest-29634aa-20261210/mpcap-2.4-result.txt), [pool output](assets/zmag-multipath-retest-29634aa-20261210/mp-step2-pool.txt))

### 2c. Size panes — PASS

| Source | Value |
|---|---|
| Create pane | about 5.8 TB usable |
| `zfs list -Hp -o used,avail` | 779,712 + 5,666,805,914,176 B ≈ 5.67 TB |
| Contents pane | "779.7 KB used of 5.7 TB · 0 mags" |
| Pool health | "raidz1 · 4 drives · 5.7 TB · 779.7 KB used" |
| `zpool list -Hp` size (raw) | 7,988,639,170,560 B (3 TB drive counted at 2 TB) |

The pool health list names the drives `sdk`, `sdl`, **`dm-1`**, `sdn`.

![Pool health](assets/zmag-multipath-retest-29634aa-20261210/mpcap-2.6-health-150x42.png) ![Contents](assets/zmag-multipath-retest-29634aa-20261210/mpcap-2.9-contents-zmag-03.png)

### 2d. SMART on the HGST — refused (known limit)

`m` + password on the `dm-1` row: popup "**Read SMART of dm-1 did not run** — the helper refused: smartctl could not read /dev/dm-1 — any key closes". The status line repeats "Read SMART of dm-1: the helper refused: smartctl could not read /dev/dm-1". Log: `2026-12-10T09:21:10Z WARN zmag Read SMART of dm-1 by magvault failed: the helper refused: smartctl could not read /dev/dm-1`. That was the password-accepted refusal path, and it is clear and logged. By hand, `smartctl -H /dev/sdm` works (SMART Health Status: OK), while `smartctl -i /dev/dm-1` fails. This matches the limit Wium described (an mpath device has no sdX name); it just refuses instead of reading a member path.

![SMART refusal popup](assets/zmag-multipath-retest-29634aa-20261210/mpcap-2.7-smart-dm1.png)

### 2e. Destroy — PASS

- Quit the TUI; `zpool destroy zmag-03` at 11:22:03 SAST (09:22:03Z); `zpool list` shows wildraid only.
- `wipefs -a` on exactly these: by-id `-part1`, `-part9` and the whole disk for `wwn-0x5000c50090a46e0d`, `wwn-0x5000c500a27ffad0` and `wwn-0x5000039aabb80159`; and **`/dev/disk/by-id/dm-uuid-mpath-35000cca05859fccc`** for the HGST (4 `zfs_member` labels erased; there is no `-part1`/`-part9` on an mpath device without partitions). I did not write to sdm or sdo directly.
- After: sdk, sdl, sdn, sdm and sdo have an empty `wipefs -n`, no partition table and no partitions; `wipefs -n` on the mpath device is empty (the `zfs_member` is gone from `lsblk`). `/mnt/zmags/zmag-03` and `/mnt/zmags` were removed.
- **multipathd:** active; the `mpatha` map is still there, as it should be (the disk is multipath-managed again), both paths active ready running, no errors in the journal. The multipath map was not flushed.
- Reopened the TUI: **zmag-03 "primary · not plugged in · last seen 2026-12-10"** (5.7 TB · 0 mags); zmag-01 and zmag-02 also "not plugged in".
- Left in place: `/etc/sudoers.d/magvault-zmag` and the magvault password.

![After destroy](assets/zmag-multipath-retest-29634aa-20261210/mpcap-3.1-after-destroy.png)

## Findings

1. **SMART on a multipath member always refuses** ("smartctl could not read /dev/dm-1"), so the TUI can't show SMART for the HGST while it is multipath-managed. The refusal text is clear but doesn't say that this is a multipath device or how to read it (smartctl works on `sdm` or `sdo`). Wium already knows about this limit; the sdX-based read could use a member path, or the refusal could say so.
2. **Pool health names the drive `dm-1`**, not the by-id path or the sdX members, so the operator has to map `dm-1` to the disk (`multipath -ll`) themselves. The create pane's note "multipath (sdm sdo)" helps there, but pool health doesn't repeat it.
3. **Whole device, no partition:** ZFS wrote its labels straight onto the mpath device (`whole_disk: 0`), unlike the other three drives, which get `-part1`/`-part9`. That works, but a destroy has to wipe the mpath device itself, as the brief's `-part1`/`-part9` loop doesn't apply to it.
4. **The by-id wwn link moves:** with multipath active, `wwn-0x5000cca05859fccc` points to `dm-1` instead of sdm. Anything that wiped by that wwn would now hit the multipath device (which is fine here), so scripts must not assume the link is a plain disk.
5. The create-pane row shows the device name `dm-1` where the earlier test showed `sdm`; the model, 3.0 TB and "one disk" are right.
6. The mpath path is untested beyond create/destroy: no copy or scrub was run on the multipath vdev, and failing one path was not tried.

Not new: the progress-bar and SAS SMART-panel notes from the 29634aa retest still apply (the SAS fields were never reachable here).

## Final state

- `/etc/multipath.conf`: blacklist **removed**; the original three-line `defaults` block is back (sha256 `fa2defca…e570`).
- Backups in `/home/magvault/backup-20261210-pre31dd6bb/`: `multipath.conf.pre-blacklist` (original), `multipath.conf.pre-unblacklist` (with the blacklist), `etc-multipath.pre-blacklist` and `etc-multipath.pre-unblacklist` (identical to each other).
- `mpatha` (sdm + sdo) is active again and the other three spares are not multipathed; all four drives are blank. `zpool list` shows wildraid only.
- Captures: `mpcap-*.txt` and `.png` in [the assets folder](assets/zmag-multipath-retest-29634aa-20261210/); command output in [assets/zmag-multipath-retest-29634aa-20261210/mp-step1.txt](assets/zmag-multipath-retest-29634aa-20261210/mp-step1.txt), [assets/zmag-multipath-retest-29634aa-20261210/mp-step2-pool.txt](assets/zmag-multipath-retest-29634aa-20261210/mp-step2-pool.txt) and [assets/zmag-multipath-retest-29634aa-20261210/mp-step3-destroy.txt](assets/zmag-multipath-retest-29634aa-20261210/mp-step3-destroy.txt).
