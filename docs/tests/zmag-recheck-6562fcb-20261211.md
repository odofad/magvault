# Zmag recheck on elever (`6562fcb`), 2026-12-11: the failing-drive refusal, copy order, screen tour

- **Status:** **PASS.** The helper refused the failing Seagate Z1Z91EMK before any write. Serve remembered it about 1 s later. From then on it is red, "SMART failing", in `n` and in `r`: Space refuses it and the replace cursor never lands on it. Six quick `Down c` copies ran in keypress order and all verified. Everything was put back. The screen review found display defects only (no risk to data). They are listed under "Screen review" and "Findings".
- **Date:** 2026-12-11, 22:05–22:19 SAST. elever logs in UTC. Times here are SAST (UTC+2), with the log's UTC (`Z`) in brackets where it helps.
- **Tester:** Grok Bot (executor), for Wium. Rules: `docs/testing-guidelines.md` sections 10 and 11, and `docs/screen-tour.md`.
- **Rules kept:**
  - Drives were picked by serial and WWN only. Every path's serial (`vpd_pg80`) was checked again just before the step 1 create, the step 2 create and the clean-up wipe (`step1-verify-before-create.txt`, `step2-verify-before-create.txt`, `step4-cleanup.txt`).
  - **Not touched:** the four 8 TB Toshiba MG06ACA8 drives of the old pool `zmag` (Z9J0A0X7FKRE, 99C0A015FKRE, 99Q0A09JFKRE, 5930A070FKRE), wildraid's drives, the OS SSD, the USB stick, sshd, `authorized_keys`, the orphan mag folders and `/etc/multipath.conf` (sha256 `fa2defca…e570` before and after). The 8 TB drives show the same partitions, labels and PARTUUIDs at the end (udev view only, no I/O). No `multipath -F` or flush was run.
  - **No `zpool import` was run in any form.** The `i` popup was opened for the screen tour and cancelled with Esc ("nothing was run"). `zpool history` still has only the two wildraid imports from 2 and 4 December.
  - **Z1Z91EMK (`mpathb`, dm-2, sdp/sdq):** the only access was the helper's create check in step 1, as Wium allowed. That check is `blkid -p /dev/dm-2` (in `check_raw`, run on all four drives first) and then the one `smartctl -i -H` through its first path. Nothing else read or wrote it. I ran no smartctl, no `wipefs -n` and no `blkid` on it myself. **The step 1 `wipefs -n` check was skipped for Z1Z91EMK under this rule**: its udev view showed no partitions, no holders and no by-id `-part` links. It was never put in a pool. It has no kernel lines from 22:05 to 22:19 SAST.
  - The magvault password went only into the TUI popup (pasted from a tmux buffer loaded over stdin). The sudo states used the literal `wrongpass`. A `grep -F -f` check against a protected pattern file outside the repository found the password nowhere in this report or its assets.
  - The TUI was driven in tmux at 150x42 (and 120x36 for the tour). No code was changed. Auto-backup stayed off (`zmag_auto_backup: off`, and `a` was never pressed on the main view). The other root jobs on elever were not touched, and nothing was rebooted. No stray sqlite file was created.
  - **Slips:**
    - In step 1, my first marking burst marked sdo (314AKTRKFWCC) as the fourth drive, and the Space on dm-2 was refused with "four drives are marked already". I unmarked sdo and marked dm-2 before Enter (cap-1.2 shows the right four). Nothing was sent.
    - My first `lsblk` in `step0-other.txt` used a glob that lsblk rejected. The 8 TB view is in `step-final.txt`.
    - For the tour I copied two more mags (ba5b83, ad4047) at 120x36, to capture the burst and running states at that size. They went to zmag-11 only, which was then destroyed.

## Result

| Step | Result |
|---|---|
| 0 Deploy `6562fcb` (backup, snapshot, build, install, schema 4, preconditions) | **PASS** |
| 1 The failing drive is refused and remembered (3b) | **PASS**: refused before any write, WARN logged, remembered 1 s later, red and refused by Space, no kernel lines |
| 2 zmag-11, the replace popup, the copy order | **PASS**: dm-3 preselected, the cursor never on dm-2 in 9 presses, six copies in keypress order, all verified |
| 3 Screen tour (zmag, zmag-snaps, zmag-health, zmag-create, zmag-bin, sudo) | **PASS with display findings**: 23 of 38 states captured at both sizes, 15 not reachable (listed in `index.md`) |
| 4 Clean up | **PASS**: wildraid only, five test drives blank, zmag-11 forgotten, mount dir removed, mpatha both paths up, auto-backup off, Z1Z91EMK still remembered |

## 0. Deploy: PASS

- **Backup (22:05:19 SAST):** `/home/magvault/backup-20261211-pre6562fcb/` holds:
  - `magvault.6116c92` (`fa06b6df…d958`) and `magvault-helper.6116c92` (`beef306c…b99f`);
  - `config/` (from `/home/magvault/config`) and `etc-magvault/`;
  - `magvault.sqlite`, made with `sqlite3 .backup`. Its integrity check returned ok, schema 3.
- **Snapshot:** `wildraid/magvault/db@pre-6562fcb`, taken at 22:05 SAST.
- **Pull:** `git pull --ff-only` brought in 7879316, 6af7326, 300dd60 and 6562fcb (plus report commit 550e1bb), to `6562fcb9d4f3 docs: screen tour lists the SMART failing states`. `cargo build --release` took 31.1 s.
- **Install (22:06:06 SAST):** serve was stopped. `install -o root -g root -m 0755` put the binaries at `/usr/local/bin/magvault` and `/usr/lib/magvault/magvault-helper`, the same paths, owner and mode as before (root:root 755). `magvault-serve` started at 22:06:06 (`serve started (client commits)`), with no WARN or ERROR at start.

| Binary | sha256 (`6562fcb`) | before (`6116c92`) |
|---|---|---|
| `/usr/local/bin/magvault` (= `/proc/208481/exe`, serve) | `05cfcbd7d3b9c975488fde7015a5e2fbf45e2539f11e9db682e3d62b462c3bd0` | `fa06b6df…d958` |
| `/usr/lib/magvault/magvault-helper` | `ad299f59931293821ae636cb764eaad725ec8bc9e1d0d1e0ac9b2f0f8c91b60b` | `beef306c…b99f` |

- **Schema:** `select value from meta where key='schema_version'` prints **4**. `.schema failing_drives` shows `serial TEXT PRIMARY KEY, said, seen_at, seen_by` (0 rows before step 1).
- **Preconditions (22:06 SAST):** `zpool list` showed wildraid only. The five test drives were blank (`wipefs -n` empty, `blkid -p` rc 2, no partitions, no holders: `step0-blank.txt`). The mpatha active path was 4:0:0:0 (sdg), with 4:0:2:0 (sdh) enabled. Both were `active ready running`. mpathb was present (slaves sdp, sdq) and untouched.

| Serial | Model | Kernel name now | by-id | Role |
|---|---|---|---|---|
| P9HLH5VW | HGST HUS724030ALS640 3 TB SAS | `mpatha` = dm-1 (sdg 4:0:0:0 + sdh 4:0:2:0) | `dm-uuid-mpath-35000cca05859fccc` | member (steps 1, 2) |
| ZC20L2LA | Seagate ST2000NM0055 | sdi 4:0:3:0 | `wwn-0x5000c500a27ffad0` | member (steps 1, 2) |
| Z1X6PD0V | Seagate ST2000NM0033 | sdk 4:0:5:0 | `wwn-0x5000c50090a46e0d` | member (steps 1, 2) |
| 314AKTRKFWCC | Toshiba MG04ACA2 | sdo 4:0:9:0 | `wwn-0x5000039aabb80159` | member (step 2) |
| Z1Z9V8K5 | Seagate ST4000NM0023 4 TB SAS | `mpathc` = dm-3 (sdr + sds) | `dm-uuid-mpath-35000c5008463b353` | the blank for `r`, never written |
| Z1Z91EMK | Seagate ST4000NM0063 | `mpathb` = dm-2 (sdp 4:0:11:0 + sdq 4:0:12:0) | `dm-uuid-mpath-35000c50083def087` | FAILING: marked in step 1 only |

## 1. The failing drive is refused and remembered (3b): PASS

- TUI at 150x42, `z`, `n` (cap-1.1): **dm-2 `ST4000NM0063` `Z1Z91EMK` 4.0 TB `raw`**, `multipath (sdp sdq) (one disk)`. It was not known yet.
- I marked dm-1 P9HLH5VW, sdi ZC20L2LA, sdk Z1X6PD0V and dm-2 Z1Z91EMK (cap-1.2; see the slip above). At 22:07:55 SAST every path's serial matched, and the by-id names were the expected WWNs. Enter, then the password popup (cap-sudo-popup-empty) and the password. **Enter was sent at 22:08:16.5 SAST.**
- **The refusal (cap-1.3, PNG):** a notice titled **`Create zmag-11 (primary) from dm-1 sdi sdk dm-2 did not run`**, with these lines:
  ```text
  magvault-helper: dm-2 (serial Z1Z91EMK): SMART says this drive is failing; it is not used
  the helper refused: dm-2 (serial Z1Z91EMK): SMART says this drive is failing; it is not used
  any key closes
  ```
  The footer, in amber, says the same: `Create zmag-11 (primary) from dm-1 sdi sdk dm-2: the helper refused: dm-2 (serial Z1Z91EMK): SMART says this drive is failing; it is not used`.
- **Nothing was written (22:08:29 SAST, `step1-after-refusal.txt`):**
  - `zpool list` showed wildraid only.
  - `zpool history` still has one `zpool create` (wildraid's, from 27 November).
  - `wipefs -n` was empty on `dm-uuid-mpath-35000cca05859fccc`, `wwn-0x5000c500a27ffad0` and `wwn-0x5000c50090a46e0d`, none of which has `-part` links. Z1Z91EMK was skipped by rule; its udev view shows no partitions or holders.
  - There is no `/mnt/zmags/zmag-11`, and the kernel log has no partition lines.
- **Log (UTC → SAST):**
  ```text
  2026-12-11T20:08:18Z (22:08:18)  WARN  zmag  Create zmag-11 (primary) from dm-1 sdi sdk dm-2 by magvault failed: the helper refused: dm-2 (serial Z1Z91EMK): SMART says this drive is failing; it is not used
  2026-12-11T20:08:19Z (22:08:19)  INFO  zmag  drive-failing by magvault: drive Z1Z91EMK is remembered as SMART failing: red and skipped in the drive lists
  ```
  The WARN came about 1.5 s after Enter and "remembered" 1 s after the WARN.
- **`failing_drives`:** `Z1Z91EMK|magvault|2026-12-11T20:08:19Z|the helper refused: dm-2 (serial Z1Z91EMK): SMART says this drive is failing; it is not used`.
- After the notice closed (cap-1.4), dm-2's state already read "SMART failing", but it **stayed marked `[x]`** (finding 2). Esc, `n` again (cap-1.5, PNG): dm-2's row is **red** (bold, colour 1) with "SMART failing", and it is unmarked. Down to dm-2, Space (cap-1.6, PNG): the footer says in amber **`dm-2 (Z1Z91EMK) is SMART failing; it is not used`**, and the row stays `[ ]`, "0 of 4 marked". At 120x36 the same message shows whole, but the row reads "SMART fa…" (finding 3).
- **dmesg 22:06–22:09 SAST (`step1-dmesg.txt`):** no entries apart from apparmor and audit, and **no line from Z1Z91EMK** (sdp, sdq, 4:0:11:0, 4:0:12:0, 252:2, dm-2).

## 2. zmag-11, the replace popup and the copy order: PASS

- **Create:** in `n` I marked dm-1 P9HLH5VW, sdi ZC20L2LA, sdk Z1X6PD0V and sdo 314AKTRKFWCC (cap-2.1: "mixed sizes: each drive used at 2.0 TB", `[!] Drives dm-1 sdi sdk sdo will be erased.`). Role primary. Serials were checked again at 22:09:24 SAST. Enter, password. **zmag-11 was created at 22:09:47 SAST**:
  ```text
  zpool create -f -o ashift=12 -O recordsize=1M -O compression=lz4 -O atime=off -O magvault:type=zmag -O magvault:role=primary -m /mnt/zmags/zmag-11 zmag-11 raidz1 /dev/disk/by-id/dm-uuid-mpath-35000cca05859fccc /dev/disk/by-id/wwn-0x5000c500a27ffad0 /dev/disk/by-id/wwn-0x5000c50090a46e0d /dev/disk/by-id/wwn-0x5000039aabb80159
  ```
  It is ONLINE as raidz1 (dm-1, sdi, sdk, sdo), and serve logged "seen for the first time" at 22:09:49. The new zmag was not selected after the create (finding 5). I moved to it with →.
- **Replace popup:** `p`, Tab, ↓ to sdi (ZC20L2LA), `r` (cap-2.5, PNG). It shows `Replace sdi with:`. **dm-2 ST4000NM0063 Z1Z91EMK 4.0 TB "SMART failing" is red** (bold, colour 1). **dm-3 ST4000NM0023 Z1Z9V8K5 4.0 TB is chosen (▶)**. I pressed `Up Up Down Down Up Down Down Up Up`, one key at a time with a capture after each. **The ▶ stayed on dm-3 after every press** (`step2-replace-cursor.txt`, cap-2.6, PNG). Esc. `zpool history zmag-11` has the create only, so no replace was made.
- **Copy order:** on the mag list, starting on `20261127_fbbc7e`, I sent `Down c Down c Down c Down c Down c Down c` as one burst at 22:11:31.83 SAST. 0.3 s later the footer read `kept: sent when serve has answered (5 kept) (1 request(s) sent, waiting)` (cap-2.7, PNG). The Operations pane then showed the queue in key order (cap-2.8).

| # | Key order (mag under the cursor at `c`) | queued (log) | started (log) | verified (log) |
|---|---|---|---|---|
| 1 | 20261127_f0ec99a3 | 22:11:33 | 22:11:36 | 22:11:38 |
| 2 | 20261127_ea289188 | 22:11:35 | 22:11:43 | 22:11:45 |
| 3 | 20261127_e5c2fb31 | 22:11:35 | 22:11:50 | 22:11:51 |
| 4 | 20261127_dc775fce | 22:11:35 | 22:11:57 | 22:11:58 |
| 5 | 20261127_d6d7e069 | 22:11:36 | 22:12:04 | 22:12:05 |
| 6 | 20261127_c99a8220 | 22:11:36 | 22:12:11 | 22:12:12 |

**The "copy of … started" lines match the key order exactly**, including the three queued in the same second (22:11:35) and the two in 22:11:36. All six were logged "copied to zmag-11 and verified (copy 1)". The burst took 40 s from the keys to the last verify. The mags pane shows `●` for all six in column 11 (cap-2.9). The full log is in `step2-copy-log.txt`.

## 3. Screen tour: PASS with display findings

Every state at 150x42 and 120x36, as text, with a PNG for the colour states. The list, and why the rest were not captured, is in [assets/zmag-recheck-6562fcb-20261211/index.md](assets/zmag-recheck-6562fcb-20261211/index.md).

- **Captured (23 of 38 states):**
  - **zmag:** one zmag with mags and copies; the tab strip scrolled with ‹ › (elever knows 11 zmags, so the "nine zmags" state was reachable); a forgotten zmag; copy running; the `c` burst kept; eject; forget popup; import popup.
  - **zmag-snaps:** list (empty).
  - **zmag-health:** ONLINE; multipath with both paths up; SMART panel (SAS dm-1, ATA sdi); replace popup with a drive chosen; the failing drive in red.
  - **zmag-create:** raw list; dual-ported rows; mixed sizes; four marked; failing red with Space refused; password popup.
  - **zmag-bin:** empty.
  - **sudo:** typing (dots); wrong password refusal.
- **Not captured (15), because this run did not set them up:**
  - **zmag:** no zmag (ten forgotten zmags are on record); a remote station.
  - **zmag-snaps:** hold, destroy confirm and held refusal (no snapshots).
  - **zmag-health:** DEGRADED; path down; replace popup with nothing chosen (only one usable drive, so it is preselected); "not listed" in the replace popup; helper refusal notice from `r` (the failing drive cannot be chosen, and a second SMART query on it is not allowed).
  - **zmag-create:** "not listed" line.
  - **zmag-bin:** four bin states (no evicted mags).
- The SMART panel states read SMART on dm-1 (through sdg) and sdi, both test drives, with the password at 22:16:29 and 22:16:52 SAST. The wrong password `wrongpass` was refused at 22:16:05 (WARN `Read SMART of dm-1 by magvault failed: sudo did not accept the password; nothing was written`).

## Screen review

Every capture in the assets folder was read. These are the ones where something is wrong:

| Capture(s) | What is wrong | Kind |
|---|---|---|
| cap-1.3-create-refused-150x42 | The refusal is said twice: `magvault-helper: dm-2 …` and `the helper refused: dm-2 …`. The second line runs into the right border with no margin (`…it is not used║`). The notice is not coloured, while its footer copy is amber. | wording, overlap, colour |
| cap-zmag-create-failing-space-refused-120x36, cap-zmag-create-four-marked-120x36, cap-sudo-popup-empty-120x36 | The state column cuts "SMART failing" to **"SMART fa…"** at 120x36, so the warning word is lost. | cut off |
| cap-1.4-after-notice-closed-150x42 | After the refusal, dm-2 reads "SMART failing" but stays `[x]` marked, and the confirm pane still says `[!] Drives dm-1 sdi sdk dm-2 will be erased.` Enter would send the same create again. | selection |
| cap-1.2, cap-sudo-popup-empty-150x42, cap-zmag-create-four-marked-120x36, cap-sudo-popup-empty-120x36 | The footer `four drives are marked already; unmark one first` stays after the marks are fixed, through the Enter and the password popup. Later `dm-2 (Z1Z91EMK) is SMART failing; it is not used` stays in the same way after four other drives are marked. | stale text |
| cap-2.4, cap-2.5, cap-2.6, cap-zmag-snaps-*, cap-zmag-bin-empty-* | Footers carry over from other screens: `zmag-11 created and mounted…` on pool health, and `Import the zmags on the attached drives: cancelled; nothing was run` on the snapshots and recycle bin screens. | stale text |
| cap-2.3-created-150x42 | After the create, the contents pane still shows zmag-01 (forgotten). The new zmag-11 is not selected, although the confirm pane said "New zmag then appears in the contents pane". | selection |
| cap-2.9, cap-zmag-one-selected-mags-copies-*, cap-zmag-copy-running-* | After the burst, the footer joins all six "copy of … queued: …" texts into one line, cut off at both sizes. | cut off |
| cap-sudo-popup-empty-150x42 | The create password text wraps as `…needs your sudo` / `password.` with the second line outside the popup's left margin. cap-2.2 (150x42) and cap-sudo-popup-empty-120x36 run `password.` into the right border. | overlap |
| cap-sudo-wrong-password-refused-* | It shows sudo's own `sudo: Authentication required but not attempted` (confusing), and "nothing was written" for a SMART read (the WARN says the same). The popup is not coloured, although the tour marks this state [c]. Only the footer is amber. | wording, colour |
| cap-zmag-health-replace-failing-red-* | The popup still says "A drive SMART calls failing is refused by the helper.", but such a drive is now skipped and cannot be chosen. | wording |
| cap-zmag-forgotten-selected-*, cap-4.2 | `suspect: the zmag was forgotten (destroyed or ret…` is cut at 150x42 and at 120x36 (`…forgotten…`). | cut off |
| cap-zmag-copy-running-150x42 / 120x36 | The running copy shows no progress figure. These copies take 1–3 s, so progress may never show, and the "with progress" state could not be judged. | not judged |
| cap-zmag-snaps-list-* | In the Scope pane, every other zmag reads "away", but zmag-11 has no status word. | wording |
| 120x36 main view (`cap-zmag-one-selected-mags-copies-120x36` etc.) | The key line drops `F1`, which still works. | key not shown |

No capture showed a preselected destructive choice. In `r`, dm-3 (the only usable blank) is preselected, as specified.

## Findings

1. **The refusal notice repeats itself and touches its border** (cap-1.3). Show the helper's sentence once, for example `dm-2 (serial Z1Z91EMK): SMART says this drive is failing; it is not used`. Give the popup a one-column inner margin, or wrap the line. Colour the refusal line red or amber, as the footer is.
2. **A drive that has just been refused stays marked** (cap-1.4). When the `drive-failing` answer comes back, unmark that drive and redraw the `[!]` erase line, so that Enter cannot resend a create that is sure to fail.
3. **"SMART failing" is cut to "SMART fa…" at 120x36** in the `n` list. Give the state column room for "SMART failing" (the model column can lose two characters), or use a shorter red word ("failing") at narrow widths. Add it to the both-sizes screen test, as section 11 asks for warnings.
4. **Footers outlive their screen and their cause.** Clear the status line on a screen change and after the next successful key (for example "four drives are marked already…" after a good mark, or "Import … cancelled" on the snapshots and bin screens).
5. **The new zmag is not selected after the create** (cap-2.3). Select its tab, as the confirm pane promises.
6. **The burst footer is one long, cut-off line** (cap-2.9). Summarise it, for example `6 copies queued to zmag-11 (rsync, then a hash check)`.
7. **The sudo popup prompt wraps badly** (cap-sudo-popup-empty-150x42, cap-2.2). Wrap within the popup's inner margin.
8. **The wrong-password notice** shows sudo's second line and says "nothing was written" for a read. Drop sudo's `Authentication required but not attempted` and say "sudo did not accept the password; nothing was run" (in the WARN too). Colour it as the tour expects.
9. **The replace popup's note** should read like the new behaviour, for example `Red: SMART failing, skipped (never chosen).`
10. Small items: `suspect: the zmag was forgotten (destroyed or retired)` is cut off at both sizes; zmag-11 has no status word in the snapshots Scope pane; `F1` is missing from the 120x36 key line; no progress is visible for short copies.

None of these is blocking. None puts data at risk.

## 4. Clean up: PASS

- I quit the TUI (Esc, Esc, `q`) and checked that no `ui` process was left. At 22:17:43 SAST all four members were checked again by serial on every path.
- **`zpool destroy zmag-11` at 22:17:44 SAST.** `wipefs -a`:
  - `wwn-…-part1`, `-part9` and the whole disk for ZC20L2LA, Z1X6PD0V and 314AKTRKFWCC (zfs_member labels, GPT headers and PMBR erased);
  - `dm-uuid-mpath-35000cca05859fccc` for mpatha (zfs_member labels: ZFS used the map whole, with no partitions). Its sdX paths were not used.
- No `mpatha-part*` map appeared, so none had to be removed (`step4-cleanup.txt`).
- TUI `z`: zmag-11 showed "not plugged in · last seen 2026-12-11" (cap-4.1). `x` opened the forget popup; I typed `zmag-11` and pressed Enter. The log shows `zmag-11 forgotten: its 8 copy(ies) no longer count` (22:18:47 SAST, cap-4.2). `n` afterwards showed the four test drives as raw and Z1Z91EMK still red (cap-4.3). I quit the TUI.
- At 22:19:16 SAST I removed the empty `/mnt/zmags/zmag-11` (`/mnt/zmags` is now empty).

**End state (22:19 SAST, `step4-blank-check.txt`, `step-final.txt`):**
- `zpool list`: **wildraid only** (ONLINE).
- **All five test drives are blank:** `wipefs -n` empty, `blkid -p` rc 2, no partitions, no holders. They are P9HLH5VW (dm-1), ZC20L2LA (sdi), Z1X6PD0V (sdk), 314AKTRKFWCC (sdo) and Z1Z9V8K5 (dm-3).
- **mpatha has both paths `active ready running`:** 4:0:0:0 (sdg) is active, and 4:0:2:0 (sdh) is enabled. Both SCSI states are `running`.
- **Auto-backup is off.**
- **`failing_drives` keeps Z1Z91EMK** (`Z1Z91EMK|magvault|2026-12-11T20:08:19Z`), as the brief asks.
- The 8 TB `zmag` drives are untouched (same partitions, labels and PARTUUIDs). Z1Z91EMK has its map present, with no kernel lines.
- `magvault-serve` and `multipathd` are active. The installed and running binary is `05cfcbd7…3bd0`, and the helper is `ad299f59…b60b`. `/etc/multipath.conf` is unchanged.

## dmesg for the test window (22:05–22:19 SAST, apparmor and audit lines left out)

```text
20:09:43Z (22:09:43)  kernel:  sdi: sdi1 sdi9        (zpool create zmag-11)
20:09:44Z (22:09:44)  kernel:  sdk: sdk1 sdk9
20:09:45Z (22:09:45)  kernel:  sdo: sdo1 sdo9
```

There are no timeouts, aborts, resets or I/O errors from any drive. There are **no lines from Z1Z91EMK**, and multipathd logged nothing (`step-log-dmesg.txt`).

## Log (2026-12-11.log, 20:06–20:19Z)

The full excerpt is in `step-log-dmesg.txt`. There are no ERROR lines. The two WARNs are expected: the step 1 refusal, and the `wrongpass` refusal for the tour. No password appears anywhere.

## Backup

`/home/magvault/backup-20261211-pre6562fcb/` and the snapshot `wildraid/magvault/db@pre-6562fcb`.

## Files

All of these are in [assets/zmag-recheck-6562fcb-20261211/](assets/zmag-recheck-6562fcb-20261211/):
- `index.md`: every capture, plus the screen-tour coverage.
- The captures: `cap-*.txt` and `cap-*.ansi`, with `.png` renders of the colour states (`ansi2png.py`).
- The step logs: `step*.txt`.
- The scripts used: `backup.sh`, `verify.sh`, `blank.sh`, `drives.sh`, `other.sh`, `cleanup.sh`, `cc.sh`, `both.sh`.
