# Zmag replace and multipath failover on real drives, elever (`6ce2292`), 2026-12-11

- **Status:** **PASS, with one display check FAILED.** The drive replace, resilver, scrub and copy verify all passed. The multipath failover worked: copies and a scrub kept running and verified with mpatha's active path offline, the pool stayed ONLINE, and multipathd put the path back 2.9 s after it was restored. The one failed check: **pool health does not show the missing path.** It kept reading `multipath (sdg sdh)` while sdg was `failed faulty offline`. This is a display gap and puts no data at risk, so the run went on to the clean-up. See also finding 2: the replace popup offers the failing drive first.
- **Date:** 2026-12-11, 15:51–16:03 SAST. elever logs in UTC. Times here are SAST, with the log's UTC (`Z`) in brackets.
- **Tester:** Grok Bot (executor), for Wium. This run follows the [6ce2292 group retest](zmag-group-6ce2292-20261211.md). No deploy was run: the installed build is `6ce2292`.
- **Rules kept:**
  - Drives were picked by serial and WWN only. Serials were checked again just before the create, the replace, the GPT wipe on the blank and the final wipe.
  - **Not touched:** the four 8 TB Toshiba MG06ACA8 drives of the old pool `zmag` (Z9J0A0X7FKRE, 99C0A015FKRE, 99Q0A09JFKRE, 5930A070FKRE), pool `wildraid` (P6G52P4N, P6G525DN, YFGBEVXA, YFGBEWPA), the OS SSD, the USB stick, sshd, `authorized_keys` and the orphan mag folders. The 8 TB drives' partitions, labels and PARTUUIDs are the same before and after (udev view, no I/O to them).
  - **The failing Seagate ST4000NM0063 Z1Z91EMK (`mpathb`, dm-2) had no I/O from this test.** It was never marked or chosen, and there were no kernel timeouts, aborts or resets (from it or any other drive) between 15:50 and 16:02 SAST.
  - **No `zpool import` was run in any form.** The TUI's `i` (import) was never pressed. Pools were checked with `zpool list` and `zpool status <name>` only.
  - `/etc/multipath.conf` is unchanged (sha256 `fa2defca…e570`). No `multipath -F`, flush or map reconfiguration was done. The one dm change was removing the stale kpartx partition map `mpathc-part1` on the blank drive (step 1).
  - The path was taken offline by sysfs on the active path's HCTL only, from a script that always restores it (on request, on exit or after 240 s at most). It is back to `running`.
  - Auto-backup stayed off (`zmag_auto_backup: off`). No code was changed. The deployed binary matches: `magvault` sha256 `a316373b…1f01` (on disk and `/proc/<serve pid>/exe`).
  - The magvault password went only into the TUI popup. A `grep -F -f` check against a protected pattern file found it nowhere in this report or its assets.
  - The other root jobs on elever were not touched, and nothing was rebooted.

## Result

| Step | Result |
|---|---|
| 0 Preconditions (build hash, drives by serial, blank, wildraid only) | **PASS** |
| 1 Replace: create zmag-09, copy M, `r` sdi → blank, resilver, scrub, verify | **PASS**: resilver 8.44M in 1 s, scrub 0 errors, sha256 17/17 files, `diff -rq` clean |
| 2 Multipath failover: mpatha's active path offline during copies and a scrub | **PASS** for failover (pool ONLINE, 7 copies + 1 scrub ran and verified while offline, path back 2.9 s after restore). **FAIL** for the display: pool health does not show the missing path |
| 3 Clean up: destroy, wipe the five drives, forget zmag-09 | **PASS**: `zpool list` shows wildraid only, all five drives blank, zmag-09 forgotten |

## 0. Preconditions — PASS

- `/usr/local/bin/magvault` and `/proc/<serve pid>/exe`: `a316373bb71234574ea67d3bcb1f3340acce2b8d3aaccb7682b6d53af14f1c01` (= `6ce2292`). Helper: `c564cbb5…260e`. `magvault-serve` is active.
- `zpool list`: wildraid only.

| Serial | Model | Kernel name now | WWN | Role in this test | Before |
|---|---|---|---|---|---|
| P9HLH5VW | HGST HUS724030ALS640 3 TB SAS | `mpatha` = dm-1 (sdg 4:0:0:0 + sdh 4:0:2:0) | 0x5000cca05859fccc | member | blank (`wipefs -n` empty, `blkid -p` rc 2) |
| ZC20L2LA | Seagate ST2000NM0055 | sdi 4:0:3:0 | 0x5000c500a27ffad0 | member, then **replaced** | blank |
| Z1X6PD0V | Seagate ST2000NM0033 | sdk 4:0:5:0 | 0x5000c50090a46e0d | member | blank |
| 314AKTRKFWCC | Toshiba MG04ACA2 | sdo 4:0:9:0 | 0x5000039aabb80159 | member | blank |
| Z1Z9V8K5 | Seagate ST4000NM0023 4 TB SAS | `mpathc` = dm-3 (sdr 4:0:13:0 + sds 4:0:14:0) | 0x5000c5008463b353 | the blank for `r` | **old empty GPT** (`blkid -p` rc 0, PTTYPE gpt), with a kpartx map `mpathc-part1` |

Note that the sdX names differ from earlier runs (the HGST was sdm/sdo, now sdg/sdh). The table above was rebuilt from serials.

Before the test, mpatha's active path was **4:0:0:0 (sdg)** and the standby was 4:0:2:0 (sdh), as in the brief.

## 1. Replace — PASS

**Create.** TUI at 150x42, `z`, `n`. The raw-drive list showed **dm-1** (`multipath (sdg sdh) (one disk)`), sdi, sdk, sdo, and **dm-2 `ST4000NM0063` 4.0 TB "raw, unused"** (the failing drive, see finding 2). mpathc was not listed because of its GPT. I marked dm-1, sdi, sdk and sdo, checked the serials again, then pressed Enter and gave the password. The pane read `zmag-09 created and mounted` at 15:53:48 SAST (13:53:48Z).

```text
zpool create -f -o ashift=12 -O recordsize=1M -O compression=lz4 -O atime=off -O magvault:type=zmag -O magvault:role=primary
  -m /mnt/zmags/zmag-09 zmag-09 raidz1 /dev/disk/by-id/dm-uuid-mpath-35000cca05859fccc /dev/disk/by-id/wwn-0x5000c500a27ffad0
  /dev/disk/by-id/wwn-0x5000c50090a46e0d /dev/disk/by-id/wwn-0x5000039aabb80159
```

![create list](assets/zmag-replace-failover-6ce2292-20261211/cap-1.2-marked.png)

**Copy.** M (`20261127_fbbc7ec4-…`, 97,562,069 B, the smaller of M and N by 29 B), `c` to zmag-09:

```text
13:54:07Z (15:54:07)  zmag-copy by magvault: copy of 20261127_fbbc7ec4-… to zmag-09 (primary) queued: rsync of the whole mag, then a hash check
13:54:09Z (15:54:09)  copy of 20261127_fbbc7ec4-… to zmag-09 started (rsync, whole mag)
13:54:11Z (15:54:11)  20261127_fbbc7ec4-… copied to zmag-09 and verified (copy 1)
```

**Preparing the blank.** The helper accepts only drives with no signature and no holders, so mpathc's old GPT had to go first (Wium had OK'd wiping it). At 15:54:37 SAST, after checking that both slaves (sdr, sds) read serial Z1Z9V8K5 and the map's uuid was `mpath-35000c5008463b353`:
- `wipefs -a` refused with "Device or resource busy". The kpartx map `mpathc-part1` (dm-4, open count 0) held dm-3.
- `wipefs -a -f` on `/dev/disk/by-id/dm-uuid-mpath-35000c5008463b353` erased both GPT headers and the PMBR (15:54:57).
- The stale `mpathc-part1` map stayed after a udev change event. After checking that its uuid was `part1-mpath-35000c5008463b353` and its open count 0, it was removed with `dmsetup remove mpathc-part1`. The mpatha, mpathb and mpathc maps were not touched.
- Afterwards: `blkid -p` rc 2, no holders, and `multipath -ll mpathc` showed both paths active ready running.

**`r`.** `p` (pool health), Tab, sdi selected, `r`. The "Replace drive" popup listed **dm-2 ST4000NM0063 first, with the cursor on it**, and dm-3 ST4000NM0023 second. I moved to dm-3, checked the serials again (dm-3 = Z1Z9V8K5 on sdr and sds, sdi = ZC20L2LA), then pressed Enter and gave the password.

![replace popup, dm-2 preselected](assets/zmag-replace-failover-6ce2292-20261211/cap-1.8-replace-popup.png)
![dm-3 chosen](assets/zmag-replace-failover-6ce2292-20261211/cap-1.9-replace-dm3-chosen.png)

```text
13:55:52Z (15:55:52)  Replace sdi in zmag-09 with dm-3 by magvault: sdi in zmag-09 is being replaced by dm-3; resilver runs by itself
zpool history: zpool replace zmag-09 /dev/disk/by-id/wwn-0x5000c500a27ffad0-part1 /dev/disk/by-id/dm-uuid-mpath-35000c5008463b353
```

**Resilver: 8.44M in 00:00:01 with 0 errors**, finished 15:55:52 SAST. The pool holds only about 25 MB after lz4.

```text
  pool: zmag-09
 state: ONLINE
  scan: resilvered 8.44M in 00:00:01 with 0 errors on Fri Dec 11 13:55:52 2026
	NAME                                                 STATE     READ WRITE CKSUM
	zmag-09                                              ONLINE       0     0     0
	  raidz1-0                                           ONLINE       0     0     0
	    /dev/disk/by-id/dm-uuid-mpath-35000cca05859fccc  ONLINE       0     0     0
	    /dev/disk/by-id/dm-uuid-mpath-35000c5008463b353  ONLINE       0     0     0
	    /dev/disk/by-id/wwn-0x5000c50090a46e0d-part1     ONLINE       0     0     0
	    /dev/disk/by-id/wwn-0x5000039aabb80159-part1     ONLINE       0     0     0
errors: No known data errors
```

Pool health showed the new member as `dm-3  ONLINE  0 0 0  multipath (sdr sds)`, and sdi was gone from the pool.

![replace done](assets/zmag-replace-failover-6ce2292-20261211/cap-1.11-replace-started.png)

**Scrub.** `b` and the password at 15:56:18 SAST: **scrub repaired 0B in 00:00:01 with 0 errors**, and all four drives showed 0 0 0.

**Copy verify after the replace.** `diff -rq` of M on the server against M on zmag-09 gave rc 0. sha256 of every file on the server, checked against zmag-09 with `sha256sum -c`: **all 17 files OK.**

![scrub done](assets/zmag-replace-failover-6ce2292-20261211/cap-1.12-scrub-done.png)

## 2. Multipath failover — PASS (failover), FAIL (pool health display)

**Method.** `/tmp/mvrf-failover.sh` (in assets as `failover.sh`) runs as root and does the following:
- It reads the active path's HCTL from `multipath -ll mpatha` (the path under `status=active`).
- It checks that path's `wwid` is `naa.5000cca05859fccc`.
- It writes `offline` to `/sys/class/scsi_device/<HCTL>/device/state`.
- It always writes `running` back, on request, on exit or signal, or after 240 s at most.

A monitor (`mon.sh`) recorded `multipath -ll mpatha` and `zpool status zmag-09` every 2 s (`step2-monitor-log.txt`, 37 samples).

**Load.** Copies of further mags to zmag-09 were queued from the Server mags pane (`c`). There were 9 copies in total, mags of 97.6–232 MB, plus a scrub while the path was down.

**Timeline (SAST):**

| Time | Event |
|---|---|
| 15:57:21–15:57:26 | Copy of N (`20261127_f0ec99a3-…`) queued, started and verified |
| **15:57:27.44** | Active path **4:0:0:0 (sdg)**, wwid naa.5000cca05859fccc → `echo offline` → state `offline` |
| 15:57:29.91 | kernel: `sd 4:0:0:0: rejecting I/O to offline device`, `device-mapper: multipath: 252:1: Failing path 8:96`; multipathd: `sdg: mark as failed`, `mpatha: remaining active paths: 1` |
| 15:57:47–15:58:45 | **7 copies ran and verified with the path offline**: `23212cf8`, `1b69ebfd`, `20150101_81c727e3`, `41909c85`, `22b85bf3`, `05aaef20`, `20110501_a764b097` |
| 15:58:37 | **Scrub started with the path offline**: `scrub repaired 0B in 00:00:02 with 0 errors` (15:58:39), during the copies |
| **15:58:48.96** | `echo running` → state `running` (offline for 81.5 s) |
| **15:58:51.90** | multipathd: `sdg - tur checker reports path is up`, `8:96: reinstated`, `remaining active paths: 2`. kernel: `Reinstating path 8:96`. **2.9 s after the restore** |
| 15:58:50–15:58:52 | Last queued copy (`20110501_30095dc6-…`) started and verified |

**`multipath -ll mpatha`:**

```text
# before
|-+- policy='service-time 0' prio=1 status=active
| `- 4:0:0:0 sdg 8:96  active ready running
`-+- policy='service-time 0' prio=1 status=enabled
  `- 4:0:2:0 sdh 8:112 active ready running
# during (15:57:29 – 15:58:48)
|-+- policy='service-time 0' prio=0 status=enabled
| `- 4:0:0:0 sdg 8:96  failed faulty offline
`-+- policy='service-time 0' prio=1 status=active
  `- 4:0:2:0 sdh 8:112 active ready  running
# after (15:58:52 onwards)
|-+- policy='service-time 0' prio=1 status=enabled
| `- 4:0:0:0 sdg 8:96  active ready running
`-+- policy='service-time 0' prio=1 status=active
  `- 4:0:2:0 sdh 8:112 active ready running
```

After the restore, I/O stays on sdh's group and sdg is the ready standby. That is expected, because this device's `failback` is `manual`. Both paths are active ready running.

**`zpool status zmag-09`** read `state: ONLINE`, `No known data errors`, all members 0 0 0 in **all 37 samples** (before, during and after).

**Copy verify after the failover.** sha256 of every file of all **10 mags on zmag-09** against the server copies (15:59:36–16:00:25 SAST): **10 of 10 OK**, and `diff -rq` was clean for each. A scrub with both paths back (16:00:36 SAST): **0B repaired, 0 errors**.

**Pool health display: FAIL.** With sdg `failed faulty offline`, the pool health pane still read `dm-1  ONLINE  0 0 0  multipath (sdg sdh)`. It still read that 5 s later, and in a capture taken after the scrub started. It never named sdg as failed, never said "1 of 2 paths", and gave no warning. After the restore it reads the same. So the operator cannot tell from Magvault that a zmag drive is down to one path.

![health with sdg offline: still "multipath (sdg sdh)"](assets/zmag-replace-failover-6ce2292-20261211/cap-2.3-health-path-offline.png)
![copy running with the path offline](assets/zmag-replace-failover-6ce2292-20261211/cap-2.2-copy-running-offline.png)
![scrub with the path offline](assets/zmag-replace-failover-6ce2292-20261211/cap-2.4-scrub-while-offline.png)

## 3. Clean up — PASS

- The TUI was quit (Esc, `q`).
- All five serials were checked again (dm-1 = P9HLH5VW on sdg+sdh, dm-3 = Z1Z9V8K5 on sdr+sds, sdi = ZC20L2LA, sdk = Z1X6PD0V, sdo = 314AKTRKFWCC).
- `zpool destroy zmag-09` ran at 16:01:16 SAST.
- `wipefs -a` ran by by-id path (16:01:16–16:01:19), giving the result below:
  - sdk and sdo (`wwn-…-part1`): 4 `zfs_member` labels each, then the GPT (both headers) and PMBR on the whole disk.
  - sdi: the GPT and PMBR. Its `-part1` had no signature left, because ZFS cleared its labels when the replace detached it.
  - mpatha and mpathc (`dm-uuid-mpath-…`): 4 `zfs_member` labels each.
  - **Nothing was written to sdg, sdh, sdr or sds directly.**
- `/mnt/zmags/zmag-09` and the then-empty `/mnt/zmags` were removed.
- Afterwards, all five drives show `wipefs -n` empty, `blkid -p` rc 2, no partitions and no holders. `dmsetup ls` shows only mpatha, mpathb, mpathc and the root LV (no partition maps).

TUI, `z`, zmag-09 tab: `primary · not plugged in · last seen 2026-12-11 · 10 mags`. `x`, typed `zmag-09`, Enter:

```text
14:02:04Z (16:02:04)  zmag-forget by magvault: zmag-09 forgotten: its 10 copy(ies) no longer count (they come back only by copying again)
```

The pane now reads `zmag-09 primary · forgotten · its copies do not count · 0 mags`, and M and N show 0 copies. The TUI was then quit.

![forget popup](assets/zmag-replace-failover-6ce2292-20261211/cap-3.2-forget-popup.png)
![after forget](assets/zmag-replace-failover-6ce2292-20261211/cap-3.4-after-forget.png)

**Final state (16:02 SAST):**
- `zpool list`: **wildraid only**, ONLINE.
- **mpatha:** `4:0:0:0 sdg active ready running` and `4:0:2:0 sdh active ready running`. Both SCSI states are `running`, and sdh's group is now the active one (failback manual).
- **mpathc (Z1Z9V8K5):** both paths active ready running, blank.
- **The five test drives are blank.**
- **Auto-backup:** `zmag_auto_backup: off`.
- **The 8 TB `zmag` drives:** untouched (same partitions, labels and PARTUUIDs).
- **wildraid:** ONLINE.
- **Z1Z91EMK (`mpathb`):** untouched, map present, no kernel errors.
- `magvault-serve` and `multipathd` are active. `/etc/multipath.conf` is unchanged.
- The helper scripts and logs in `/tmp/mvrf-*` on elever were removed.

## Findings

1. **Pool health does not show a failed multipath path (FAIL in step 2).** The row reads `multipath (sdg sdh)` from the map's slaves, whatever their state. Suggestion: read the path states (for example `/sys/block/sdX/device/state`, or the dm table's `A`/`F` flags from `dmsetup status`). Then show `multipath (sdg failed, sdh)` or `1 of 2 paths` in amber, and log a WARN when a zmag drive loses a path.
2. **The failing drive is offered as a raw drive, and is preselected in the replace popup.** dm-2 (ST4000NM0063 Z1Z91EMK, SMART "impending failure", 1,582 uncorrected read errors) is listed as "raw, unused" in `n` and is the **first and preselected** entry in `r`. Pressing Enter in that popup would have resilvered onto a dying drive. Suggestions:
   - Show the serial in both lists (the model alone can't tell two 4 TB Seagates apart).
   - Don't preselect when there is more than one choice.
   - Flag or hide a drive whose SMART health is not OK, as the helper can read it.
3. **A blank with an old partition table cannot be used from the TUI, and nothing says why.** mpathc (an empty GPT plus a kpartx `-part1` map) was silently missing from both lists. Wiping it needed `wipefs -a -f` and `dmsetup remove` of the stale partition map. A note such as "not listed: dm-3 has a partition table" would help.
4. **Keys pressed while a request is pending are dropped.** Of a quick burst of `Down c` × 24, the `Down`s moved the cursor but only the first `c` queued a copy. The status line was `sent 1 request(s) to serve; waiting for the answer …`. With a short pause between presses every `c` worked. Two `c`s on the last row were refused with WARN `a copy of … is already queued`, which is correct. Minor.
5. **The zmag tab strip still cuts off at 150 columns.** zmag-09's tab is not visible (`… zmag-08│`), and its name shows only in the header line under it. This is cosmetic and already known.
6. A side effect of my own: a read-only `sqlite3` query against the wrong path created an empty `/home/magvault/magvault.sqlite` at 15:51:13 SAST (the real DB is `/srv/magvault/db/magvault.sqlite`). I removed it at 15:52 after checking that it was 0 bytes and that its birth time was that query. Nothing else was affected.

## Log lines (2026-12-11.log, UTC → SAST +2)

The full excerpt for 13:53–14:03Z is in `step-log-excerpt.txt`. There are no WARN or ERROR lines apart from the two "already queued" refusals (finding 4), and no password anywhere.

## Files

The captures (`cap-*.txt` and `.png`), the step logs (`step*.txt`), the 2 s monitor log and the scripts used (`failover.sh`, `mon.sh`, `cleanup.sh`) are in [assets/zmag-replace-failover-6ce2292-20261211/](assets/zmag-replace-failover-6ce2292-20261211/).
