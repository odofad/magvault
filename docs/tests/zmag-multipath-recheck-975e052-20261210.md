# Zmag manager multipath recheck on elever (`975e052`), 2026-12-10

- **Status:** **PASS.** Steps 0–5 all passed (one SAS display note, see Unexpected).
- **Date:** 2026-12-10, 12:20–12:31 SAST. elever logs in UTC; times here are SAST with the log's UTC (`Z`) in brackets.
- **Tester:** Grok Bot (executor), for Wium. Previous run: [multipath retest on 29634aa](zmag-multipath-retest-29634aa-20261210.md).
- **Rules kept:** sshd, `authorized_keys`, wildraid, the old pool `zmag`, the OS disks and the orphan mag folders untouched; no `zpool import`; `/etc/multipath.conf` unchanged (sha256 `fa2defca…e570` before and after) and the `mpatha` map never flushed or removed; auto-backup left off (`zmag_auto_backup: off`); the magvault password only entered into the TUI popup. It is absent from the daily log, this report and the captures (checked with `grep -F -f`).

## Result

| Step | Result |
|---|---|
| 0 Backup and deploy `975e052` | **PASS** |
| 1 Preconditions (mpatha, both paths; three blank spares; wildraid only) | **PASS** |
| 2 Create `zmag-04` (one dm-1 row, mixed sizes, by-id / mpath paths) | **PASS** |
| 3 Pool health: multipath note (150x42 and 120x36), SMART on dm-1, self-test, SATA comparison | **PASS** (SAS fields show `-`, the known SAS display note) |
| 4 Multipath drive in use: copy, scrub, both paths | **PASS** |
| 5 Destroy and wipe | **PASS** |

## 0. Backup and deploy — PASS

- **Backup:** `/home/magvault/backup-20261210-pre975e052/` holds `magvault.29634aa`, `magvault-helper.29634aa`, `config/`, `etc-magvault/` and `magvault.sqlite` (`sqlite3 .backup`, integrity ok). **Snapshot:** `wildraid/magvault/db@pre-975e052` (12:20 SAST, 10:20Z).
- `git pull`: `git log -1 --oneline` = **`975e052 zmag: SMART of a multipath drive through its path; pool health names the paths`**. `cargo build --release` finished in 36 s.
- Installed both binaries (root:root, 0755); `magvault-serve` restarted and is active; `/proc/<serve pid>/exe` sha256 equals the installed binary. `passwd -S magvault` = P; `sudo -l -U magvault` lists the helper. The log has no `zmags not read`.

| Binary | sha256 |
|---|---|
| `/usr/local/bin/magvault` | `c5014d94187a81ace1f7ee1fc277a41fd69e516ddd489c36fd3a99ac349bdd66` |
| `/usr/lib/magvault/magvault-helper` | `b197ed7272fae597efab82b83e33dbad601ddde0494bc8c85c486086bd3fe835` |

## 1. Preconditions — PASS

```text
mpatha (35000cca05859fccc) dm-1 HGST,HUS724030ALS640
size=2.7T features='0' hwhandler='0' wp=rw
|-+- policy='service-time 0' prio=1 status=active
| `- 3:0:12:0 sdo 8:224 active ready running
`-+- policy='service-time 0' prio=1 status=enabled
  `- 3:0:11:0 sdm 8:192 active ready running
```

The dm number is still **dm-1**.

| Serial | sdX | WWN | Multipath | `wipefs -n` / partitions |
|---|---|---|---|---|
| Z1X6PD0V | sdk | 0x5000c50090a46e0d | no (`undef`) | empty / none |
| ZC20L2LA | sdl | 0x5000c500a27ffad0 | no | empty / none |
| 314AKTRKFWCC | sdn | 0x5000039aabb80159 | no | empty / none |
| P9HLH5VW | sdm + sdo → `mpatha` (dm-1) | 0x5000cca05859fccc | yes, both paths `active ready` | empty on sdm, sdo and `/dev/mapper/mpatha` |

`zpool list` shows wildraid only.

## 2. Create — PASS

TUI at 150x42, `z`, `n`: **four rows**, with the HGST as **`dm-1  HUS724030ALS640  3.0 TB`** and "**multipath (sdm sdo) (one disk)**" under it. The next free name is **zmag-04**.

![Create list: four rows, dm-1 multipath](assets/zmag-multipath-recheck-975e052-20261210/cap-2.1-new-zmag-n.png)

([text capture](assets/zmag-multipath-recheck-975e052-20261210/cap-2.1-new-zmag-n.txt))

Marked all four drives, role primary. The Confirm pane shows "**about 5.8 TB usable**", "**mixed sizes: each drive used at 2.0 TB**" and "[!] Drives sdk sdl dm-1 sdn will be erased."

![Confirm pane](assets/zmag-multipath-recheck-975e052-20261210/cap-2.2-confirm.png)

([text capture](assets/zmag-multipath-recheck-975e052-20261210/cap-2.2-confirm.txt))

![Password popup, empty input](assets/zmag-multipath-recheck-975e052-20261210/cap-2.3-password-popup.png)

([text capture](assets/zmag-multipath-recheck-975e052-20261210/cap-2.3-password-popup.txt))

Enter + password: "zmag-04 created and mounted; serve lists it within a few seconds" after about 10 s at **12:22:26 SAST** (10:22:26Z).

### `zpool status -P zmag-04`

```text
  pool: zmag-04
 state: ONLINE
config:

	NAME                                                 STATE     READ WRITE CKSUM
	zmag-04                                              ONLINE       0     0     0
	  raidz1-0                                           ONLINE       0     0     0
	    /dev/disk/by-id/wwn-0x5000c50090a46e0d-part1     ONLINE       0     0     0
	    /dev/disk/by-id/wwn-0x5000c500a27ffad0-part1     ONLINE       0     0     0
	    /dev/disk/by-id/dm-uuid-mpath-35000cca05859fccc  ONLINE       0     0     0
	    /dev/disk/by-id/wwn-0x5000039aabb80159-part1     ONLINE       0     0     0

errors: No known data errors
```

There are three `wwn-…-part1` paths and `dm-uuid-mpath-35000cca05859fccc`, and **no `/dev/sdX`** (0 matches). `zpool history`: `zpool create -f -o ashift=12 … zmag-04 raidz1 /dev/disk/by-id/wwn-0x5000c50090a46e0d /dev/disk/by-id/wwn-0x5000c500a27ffad0 /dev/disk/by-id/dm-uuid-mpath-35000cca05859fccc /dev/disk/by-id/wwn-0x5000039aabb80159`. `zfs list -Hp -o used,avail`: 744,000 + 5,666,805,949,888 B ≈ 5.67 TB (panes: 5.7 TB).

## 3. Pool health — PASS

`p`, select zmag-04. The drive table's HGST row reads **`dm-1      ONLINE      0 0 0   multipath (sdm sdo)`** (finding 2 fixed).

![Pool health 150x42](assets/zmag-multipath-recheck-975e052-20261210/cap-3.1-health-150x42.png)

([text capture](assets/zmag-multipath-recheck-975e052-20261210/cap-3.1-health-150x42.txt))

**At 120x36 the note fits in full** ("multipath (sdm sdo)" is on the row, with room to spare). The window was resized back to 150x42 afterwards.

![Pool health 120x36](assets/zmag-multipath-recheck-975e052-20261210/cap-3.2-health-120x36.png)

([text capture](assets/zmag-multipath-recheck-975e052-20261210/cap-3.2-health-120x36.txt))

### SMART on dm-1 (finding 1)

`m` + password on the dm-1 row: the panel **fills instead of refusing** (the 29634aa build refused with "smartctl could not read /dev/dm-1"). Log: `12:23:28 SAST (10:23:28Z) INFO zmag Read SMART of dm-1 by magvault: SMART of dm-1 read`.

| Field | dm-1 (HGST, SAS), first read | dm-1 after the self-test |
|---|---|---|
| model | `-` | `-` |
| health | **OK** | **OK** |
| temperature | `-` | `-` |
| power-on hours | `-` | `-` |
| reallocated sectors | `-` | `-` |
| pending sectors | `-` | `-` |
| last self-test | `-` (none run on this drive yet) | **`Background short Completed - 508 - [- - -]`** |

Model, temperature, power-on hours, reallocated and pending show `-`: the known SAS display note (the parser reads ATA attribute names). Health and the last self-test line are filled.

`sudo smartctl -i /dev/sdm | head -5` (then the next lines): `Vendor: HGST`, `Product: HUS724030ALS640`, `Revision: A1C4`, `User Capacity: 3,000,592,982,016 bytes [3.00 TB]`. This is the same drive as the dm-1 row (the create pane showed `HUS724030ALS640`). The panel's own model field shows `-`, so it can't be compared on the panel itself.

![SMART on dm-1, first read](assets/zmag-multipath-recheck-975e052-20261210/cap-3.3-smart-dm1.png)

([text capture](assets/zmag-multipath-recheck-975e052-20261210/cap-3.3-smart-dm1.txt))

`t` + password on dm-1: "**short self-test started on dm-1; m reads the result in a few minutes**" at 12:23:57 SAST (10:23:57Z). `smartctl -l selftest /dev/sdm` showed "Background short … Self test in progress", then "Completed". After about 3 min, `m` + password at 12:26:46 SAST (10:26:46Z): last self-test = **`Background short Completed - 508 - [- - -]`**.

![Self-test started](assets/zmag-multipath-recheck-975e052-20261210/cap-3.4-selftest-started.png)

([text capture](assets/zmag-multipath-recheck-975e052-20261210/cap-3.4-selftest-started.txt))

![SMART on dm-1 after the self-test](assets/zmag-multipath-recheck-975e052-20261210/cap-3.5-smart-dm1-after-test.png)

([text capture](assets/zmag-multipath-recheck-975e052-20261210/cap-3.5-smart-dm1-after-test.txt))

**SATA comparison**, `m` on sdk (Z1X6PD0V) at 12:24:25 SAST: model ST2000NM0033-9ZM175, health PASSED, 36 C, 46,373 power-on hours, 0 reallocated, 0 pending, last self-test `-`. It fills as before.

![SMART on sdk (SATA)](assets/zmag-multipath-recheck-975e052-20261210/cap-3.6-smart-sdk.png)

([text capture](assets/zmag-multipath-recheck-975e052-20261210/cap-3.6-smart-sdk.txt))

## 4. The multipath drive in use — PASS

- **Copy:** smallest online mag, 97,553,017 B; several are tied at that size, so I used the selected `20261127_fbbc7e`. With the zmag-04 tab selected, `c`. Log:
  - `12:27:33 SAST (10:27:33Z) zmag-copy by magvault: copy of 20261127_fbbc7ec4-… to zmag-04 (primary) queued: rsync of the whole mag, then a hash check`
  - `12:27:37 (10:27:37Z) copy of 20261127_fbbc7ec4-… to zmag-04 started (rsync, whole mag)`
  - `12:27:39 (10:27:39Z) 20261127_fbbc7ec4-… copied to zmag-04 and verified (copy 2)`
- The dot under 04 is ●; copies went from 1 to **2** (it was already on zmag-01). `diff -rq` against the server copy shows no differences, and the zmag-04 manifest lists the mag.

![Copy done: copies 2, ● under 04](assets/zmag-multipath-recheck-975e052-20261210/cap-4.2-copy-done.png)

([text capture](assets/zmag-multipath-recheck-975e052-20261210/cap-4.2-copy-done.txt))

- **Scrub:** `p`, `b` + password at 12:28:36 SAST (10:28:36Z): "scrub of zmag-04 started". The scrub line shows "**scrub repaired 0B in 00:00:00 with 0 errors** on Thu Dec 10 10:28:36 2026" (zpool's own time, UTC = 12:28:36 SAST). All four drives, **dm-1 included, show 0 0 0**; `zpool status -P` agrees.
- `multipath -ll` after the copy and scrub: both paths (sdo, sdm) are still **active ready running**.

![Scrub finished, 0 errors, all drives 0 0 0](assets/zmag-multipath-recheck-975e052-20261210/cap-4.3-scrub-started.png)

([text capture](assets/zmag-multipath-recheck-975e052-20261210/cap-4.3-scrub-started.txt))

## 5. Destroy — PASS

- Quit the TUI; `zpool destroy zmag-04` at 12:29:13 SAST (10:29:13Z).
- `wipefs -a` ran on `-part1`, `-part9` and the whole disk by `/dev/disk/by-id/wwn-…` for `0x5000c50090a46e0d`, `0x5000c500a27ffad0` and `0x5000039aabb80159` (4 `zfs_member` labels, both GPT headers and the PMBR each). For the HGST it ran only on `/dev/disk/by-id/dm-uuid-mpath-35000cca05859fccc` (4 `zfs_member` labels). **Nothing was written to sdm or sdo.**
- Afterwards `wipefs -n` is empty on sdk, sdl, sdn, sdm, sdo and `/dev/mapper/mpatha`, with no partition tables. `mpatha` (dm-1) is still present with both paths active ready running; multipathd is active.
- `/mnt/zmags/zmag-04` and the then-empty `/mnt/zmags` were removed. `zpool list` shows **wildraid only**.
- Reopened `z`: **zmag-04 "primary · not plugged in · last seen 2026-12-10"** (5.7 TB · 1 mag), as expected.

![After destroy: zmag-04 not plugged in](assets/zmag-multipath-recheck-975e052-20261210/cap-5.1-after-destroy.png)

([text capture](assets/zmag-multipath-recheck-975e052-20261210/cap-5.1-after-destroy.txt))

## Log lines (2026-12-10.log, UTC → SAST)

```text
10:21:25Z (12:21:25)  INFO system  serve stopped
10:21:26Z (12:21:26)  INFO system  serve started (client commits)
10:22:26Z (12:22:26)  INFO zmag    Create zmag-04 (primary) from sdk sdl dm-1 sdn by magvault: zmag-04 created and mounted; serve lists it within a few seconds
10:22:26Z (12:22:26)  INFO zmag    zmag-04 (primary) seen for the first time, mounted at /mnt/zmags/zmag-04
10:23:28Z (12:23:28)  INFO zmag    Read SMART of dm-1 by magvault: SMART of dm-1 read
10:23:57Z (12:23:57)  INFO zmag    Start a SMART self-test on dm-1 by magvault: short self-test started on dm-1; m reads the result in a few minutes
10:24:25Z (12:24:25)  INFO zmag    Read SMART of sdk by magvault: SMART of sdk read
10:26:46Z (12:26:46)  INFO zmag    Read SMART of dm-1 by magvault: SMART of dm-1 read
10:27:33Z (12:27:33)  INFO zmag    zmag-copy by magvault: copy of 20261127_fbbc7ec4-… to zmag-04 (primary) queued: rsync of the whole mag, then a hash check
10:27:37Z (12:27:37)  INFO zmag    copy of 20261127_fbbc7ec4-… to zmag-04 started (rsync, whole mag)
10:27:39Z (12:27:39)  INFO zmag    20261127_fbbc7ec4-… copied to zmag-04 and verified (copy 2)
10:28:36Z (12:28:36)  INFO zmag    Scrub zmag-04 by magvault: scrub of zmag-04 started; progress shows in its scrub line
```

No WARN lines in this run, and no password anywhere in the log.

## Findings from the 29634aa multipath retest

| # | Finding | Now |
|---|---|---|
| 1 | SMART on dm-1 refused | **Fixed:** reads through a path, logged INFO, and the self-test runs. Most fields are `-` because of the SAS display note. |
| 2 | Pool health showed only `dm-1` | **Fixed:** "multipath (sdm sdo)" on the row, fits at 150x42 and 120x36. |
| 6 | mpath vdev untested beyond create/destroy | **Done:** copy, verify and scrub (0 errors) with both paths staying active. Path failover was not tested. |

## Unexpected

1. **SAS SMART fields:** on the HGST (SAS), model, temperature, power-on hours, reallocated and pending show `-`; only health and the last self-test are filled. `smartctl` has those values in SAS form (Product, Current Drive Temperature, Accumulated power on time, Elements in grown defect list). This is the known SAS display note, and it means the panel's model can't be matched to `smartctl -i` on screen.
2. **The SMART panel resets to sdk** when a new pool health action runs (after the scrub it showed "selected drive sdk"). Minor.
3. **Compression:** after copying a 97.6 MB mag the pane said "24.7 MB used", so lz4 compresses this test media well. Not a problem.
4. **zpool's scrub timestamp is in UTC** (elever's clock), unlike the rest of this report.

## State left on elever

- `/etc/multipath.conf` unchanged; `mpatha` (dm-1) present with both paths active. The four test drives are blank.
- `/etc/sudoers.d/magvault-zmag` and the magvault test password left in place. 975e052 is installed.
- Backup: `/home/magvault/backup-20261210-pre975e052/`; snapshot `wildraid/magvault/db@pre-975e052`.

## Captures

PNG renders of the tmux `capture-pane` text with `.txt` captures, plus `step2-pool.txt`, `step4.txt` and `step5.txt`, are in `docs/tests/assets/zmag-multipath-recheck-975e052-20261210/`. The password popup shows an empty input.
