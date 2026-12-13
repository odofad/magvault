# Serval first magvault run at `7e19732`, 2026-12-13

- **Status:** **PASS with findings. No blocking FAIL.** Phase 0, the client upload from rafiki and the 320p GPU proxy path pass on serval. The zmag create steps and the Key module check were not run (see "Not run"). Five non-blocking observations are listed under Findings.
- **Machines:** server **serval** (HP MicroServer N36L, Athlon II Neo N36L, 2 cores at 1.3 GHz, 3.3 GB RAM, Radeon Pro WX 2100, Ubuntu 26.04.1, ZFS 2.4.1), the new magvault dev box. Client **rafiki**.
- **Date:** 2026-12-13. First part 02:25–02:30 SAST; paused 02:31–02:49 SAST while a security recheck used serval ([zmag-security-78837b2-20261213.md](zmag-security-78837b2-20261213.md)); resumed 02:52 SAST and finished about 03:05 SAST. Serval logs in UTC (SAST minus 2 hours). Times below are SAST unless marked Z.
- **Tester:** Grok Bot (executor), for Wium.
- **Commit:** magvault 0.1.0 built from `7e19732c`. sha256 of `/usr/local/bin/magvault` = `3064a1b31213a6fdc4fb43126b805d3ef2351222f43dc65d695ebf9ddeb24a44`, the same as `/proc/1631/exe` at the end. `magvault-helper` = `57522880560342bbb3d8b992c10748a16d8b1ae528471d74c6fec57216ec47a7` (root:root 0755). serve was not restarted by this test (pid 1631, started 02:12 SAST).
- **Captures and samples:** [assets/serval-first-run-7e19732-20261213/](assets/serval-first-run-7e19732-20261213/) (see its [index.md](assets/serval-first-run-7e19732-20261213/index.md)).

## Rules kept (and one slip)

- No code changes. Auto-backup stayed **off**. The float disks ZC20L911 and 314AKTRKFWCC were not written; they only appear in the zmag `n` list. wildraid's drives, the OS SSD (apart from the test images and logs under `/home/serval/mvtest_20261213/`), sshd and WireGuard were not touched. Elever and the production hosts were not touched. `zpool import` was never run, in any form.
- The magvault password was **not used** in this test: no TUI password popup was opened, so there was nothing to paste into.
- Heavy copies ran with nice/ionice. The SD images went from rafiki straight to serval over the LAN; nothing large went through the box.
- The TUI was driven in my own tmux session as user magvault (150x42). No live TUI session of Wium's existed. Only navigation keys were sent.
- **Slip (first part, 02:26 SAST):** my first attempt to write magvaultclient's `authorized_keys` piped the line into `sudo tee`, while sudo's stdin was carrying the serval account password. tee got nothing, so the file was created **empty (0 bytes)**. It was checked: no password went into it. It was then rewritten the right way (a temp file plus `sudo install`, temp file removed) with the correct content.

## Result per checklist step

| Step | Result | Evidence |
|---|---|---|
| Server setup: users, datasets, config, GPU | PASS | magvault (has a password, `passwd -S` = P), magvaultclient and magvault-producer exist. Datasets `wildraid/magvault/{mags,proxies,bins,staging,db,logs,cameras,encoders,custom_encode}` are mounted under `/srv/magvault`. path.conf has all roots. ffmpeg uses h264_vaapi on `/dev/dri/renderD128`, and serve logs "encoder: GPU · default-320p-gpu". |
| Pre-test backup (guidelines §10) | PASS | `/home/magvault/backup-20261213-pre7e19732/` (binaries, config, `/etc/magvault`, unit, `sqlite3 .backup`) and snapshot `wildraid/magvault/db@pre-7e19732`. |
| Client spool group | **FIXED** | Before the fix, `.incoming/.clients` and `.results` had group magvault, so magvaultclient could neither write the spool nor read the results. Set to group magvault-spool, 2770 and 2750, as in phase1.md "Setup on courage" and elever's layout. After the fix both checks pass and a client upload works. `.producer` and `.producer-results` are untouched (group magvault; phase2.md wants magvault-producer there, not applied). |
| Client key from rafiki | PASS | One `restrict,command="/usr/local/bin/magvault gate --spool … --results … --client rafiki"` line with rafiki's existing `magvault_dit-rafiki` key, in `~magvaultclient/.ssh/authorized_keys` (0600). sshd was not touched. |
| Test media to serval | PASS | 4 SD images (1,778,384,896 bytes), rafiki to serval in 29.4 s (about 58 MB/s). sha256 identical on both hosts. |
| Client setup on rafiki | PASS | Separate client config `~/mvclient-serval` (elever's `~/mvclient` untouched), binary copied from serval, sha256 equal. `magvault projects` and `status` through the gate: "ready (magvaultclient@192.168.10.50)", "role operator". |
| Phase 0: config loads, SQLite schema | PASS | The CLI and TUI read the config. The DB has all tables. `pragma integrity_check` = ok. |
| Phase 0: create a real project | PASS | `projects create ServalTest --require-fps 25` through serve: "real project ServalTest created". |
| Phase 0: ingest a test folder | PASS | Sony A7 III card (exFAT image, mounted read-only on serval): mag `20261127_ace0c607-94df-4398-af41-b57cb3505087`, 12 files, 97.6 MB, 02:53:52. Folder name is `<shoot date>_<full uuid>`. The 50 fps card against the 25 fps project gave a WARNING that was logged to the project. Exit 0. |
| Hashes in magcard and DB | PASS | All 12 magcard sha256 values match the source card (`sha256sum -c`) and the mag copy. The DB has 12 `files` rows; the clip checksum equals the magcard value. |
| ASC MHL, C4 only | PASS | `urn:ASC:MHL:v2.0`, 12 `<c4>` entries, no other hash elements. The chain file holds the C4 of the hashlist. |
| DB: mag and clip rows | PASS | mags row `online`, size 97553017. Clip row 1920x1080, 50/1, 3840 ms, proxy_status ready. |
| 320p job record | PASS | encoder_jobs row, type 320p, profile default-320p-gpu, status done, clips_done 1. |
| Conflict test | PASS | `camera_model` edited by hand, then `reconcile <mag>`: "rewritten … (database wins: camera_model)". The magcard was restored and the old card went to `.magvault/magcard.20261213-005443.backup`. |
| Re-verify a copied file against the stored hash | PASS | `sha256sum -c` of the mag copy against the magcard manifest: OK. `reconcile --all --verify-hashes`: ok for all 3 mags. |
| 4K server ingest (FX6 card) | PASS | 726.3 MB, 12 files, 2 clips at 3840x2160 50p, 47.7 s, exit 0. |
| Client ingest, upload and commit (rafiki to serval) | PASS | PXW-FS5 card tree (24 files, 232.0 MB, mixed 25 and 50 fps): card, rafiki staging, gate/rrsync upload, serve verify and commit. Output: "server committed". `magvault status` on rafiki: "pending none". serve logged "Mag … committed from client rafiki · 232.0 MB · 24 files, 4 clips" (02:59:25). The mag is `magvaultclient:magvault-spool`, top folder 2770. All 24 file hashes on serval equal rafiki's copy of the card ([fs5_rafiki_card.sha](assets/serval-first-run-7e19732-20261213/fs5_rafiki_card.sha) and [fs5_server_mag.sha](assets/serval-first-run-7e19732-20261213/fs5_server_mag.sha), identical). `cards` on rafiki then shows "2 copies · on server [green]". |
| 320p proxy jobs on the WX 2100 | PASS (speed below) | 3 jobs done, all "on the GPU (default-320p-gpu)". The proxy of C0001 is h264 568x320, 50 fps, 192 frames, with aac audio. |
| Server views (CLI) | PASS | `status`, `projects`, `project-log`, `encoder status/show` agree with the DB (3 mags, 7 clips, 3 jobs, 3 warnings in the project log). |
| Server TUI (own tmux session, 150x42) | PASS | Dashboard, Project manager, Library, Encoder, Logs and Zmag manager captured; see the captures. |
| Logs | PASS | `/srv/magvault/logs/2026-12-13.log`: INFO ingest/encoder/project/system lines, WARN requirement lines, and the client's warning forwarded as "client rafiki …". No ERROR. |
| Key module hardware check | SKIPPED | Needs a USB stick. |
| Zmag manager: open, `n` list | PASS | `z` shows the 3 mags (copies 0), the operations strip and the "forgotten" zmag-01 tab from the security run. `n` lists exactly the two float disks (sda ZC20L911, sdc 314AKTRKFWCC, "raw") and "wildraid not a zmag, ignored", with "0 of 4 marked". Esc closed it; nothing was marked and no password was asked for. |
| Zmag create, copy, auto-backup, snapshots, eject/import, evict, replace … | NOT RUN | See "Not run". |
| Wrong password refused | NOT RUN | It needs a marked set of four drives to reach the popup. |
| `zpool import` | Not run | Not by hand, not even list-only. |

## Not run

- **Zmag steps:** a new zmag needs exactly four drives, and serval has two float disks. No zmag was created on real disks, and no loop files were set up for this test, because the first Phase 0 flow does not need a zmag. The security recheck already exercised the zmag flow on loop devices (see its report). Auto-backup stays off.
- **Key module:** needs a USB stick.

## Performance on this box

| Item | Result |
|---|---|
| Server ingest, 1080p card (97.6 MB, 12 files) | 7.1 s, about 13.8 MB/s end to end (probe, hash, rsync, verify, commit). |
| Server ingest, 4K card (726.3 MB, 12 files) | **47.7 s, 15.2 MB/s.** CPU 43% user + 12% system, 39% idle, 4% iowait. It is hash-bound on one 1.3 GHz core (SHA-256 + C4), not disk-bound. The mirror wrote at most 208 MB/s in transaction-group flush bursts, about 23 MB/s averaged over the run. |
| Client ingest and upload (rafiki to serval, 232.0 MB, 24 files) | 24.9 s end to end (stage, upload, server verify, commit), about 9.3 MB/s. The rafiki to serval card-tree copy took 3.8 s (about 60 MB/s). |
| 320p proxy, 1080p50 (C0001, 192 frames, 3.84 s) | 9 s (started 02:53:52, done 02:54:02), about 20 fps, 0.4x real time. ffmpeg used 133% of 200% CPU. |
| 320p proxy, **4K 50p** (FX6, 2 clips, 548 frames) | **104 s, about 5.3 fps, 0.1x real time.** ffmpeg used 172% of 200% CPU; total CPU 91% user + 5% system, about 2% idle; ffmpeg resident memory peaked at 595 MB. |
| 320p proxy, FS5 mixed (4 clips, about 980 frames; 1 clip 4K 25p, 3 clips 1080p50) | 75 s, about 13 fps. ffmpeg used 160% CPU. |
| Where the time goes | `default-320p-gpu` says "decoded on the CPU … scaled and encoded on the GPU". On this CPU the 4K decode is the bottleneck: both cores are pegged and the GPU is nearly idle (`gpu_busy` sampled 0% almost always, one 100% blip; the sampler runs every 2 s, so short bursts are missed). The WX 2100 is not the limit on serval; the N36L cannot feed it 4K. |
| RAM and swap | Minimum available memory 1,748 MB of 3,399 MB. **Swap 0 MB used** all run. |
| ARC | Peak 671 MB, within the 1 GiB cap (about 703 MB at the end). |
| Load average | Peak 5.28 (1 min) during the 4K encodes, on 2 cores. |
| Temperatures | YGJ84SWA 40 °C, YGK4DNBA 37 °C, CPU (k10temp) 41 °C, GPU 35 °C. |
| Samples | [samples_serval_20261213_utc.log](assets/serval-first-run-7e19732-20261213/samples_serval_20261213_utc.log), every 2 s, UTC. |

## Health: SATA, ZFS, drives

- **dmesg:** 0 hits for "interface fatal", "hard resetting", link down, I/O error or failed command from boot (02:11 SAST) to the end. All four links came up at 3.0 Gbps.
- **zpool wildraid:** ONLINE, 0 read, write and checksum errors. A scrub after the load (03:03 SAST) repaired 0 B with 0 errors.
- **YGJ84SWA UDMA_CRC_Error_Count: 246 before and 246 after the load.** The counter did not move, so the reseated caddy holds. (The "82 to 98" noted earlier that night does not match this reading; I cannot explain it, so treat 246 as the baseline.) Reallocated and pending sectors are 0 on both mirror drives; YGK4DNBA CRC is 0.
- No OOM or amdgpu faults (the only amdgpu line is the harmless "Failed to setup vendor infoframe on connector DP-2").

## Findings (all non-blocking)

1. **Client-uploaded mags have no group write below the top folder.** The committed FS5 mag has subfolders `drwxr-s---` (2750) and files `-rwxr-x---`, where phase1.md says 2770/0660. The top folder and magcard are 2770/0660. This looks like the known gap behind the earlier "magvault cannot delete the files inside those subfolders" finding. Not changed.
2. **Library bottom line says "warm 0 cold 0 pulling 0"** while the Mags pane lists 3 mags as "warm" (cap-library-150x42.txt). It may be a count taken before the first refresh; not rechecked after `r`.
3. **The dashboard still says** "Key manager and the full dashboard come later in Phase 2." although the Key module (`k`) and Zmag manager (`z`) are in the menu (cap-dashboard-150x42.txt).
4. **The forgotten zmag-01 tab stays in the Zmag manager** ("backup · forgotten · its copies do not count"). It comes from the security run and is by design.
5. **/etc/magvault is empty** (left so by the security run), so the config is found only through `~magvault/.config/magvault/config-dir`. The admin CLI as another account needs `--config /home/magvault/config`, and the checklist's `CFG=$(cat /etc/magvault/config-dir)` does not work as written. path.conf also puts `telemetry_disk` in `/srv/magvault/state` rather than `logs`. Neither affected the test.

## Left in place

- Project `ServalTest`, 3 mags (2 ingested on the server, 1 from rafiki) and their 3 proxy sets, for Wium to look at. The DB has 3 mags.
- The backup folder and the snapshot `db@pre-7e19732`. The SD images stay in `/home/serval/mvtest_20261213/images/` on serval's OS SSD (1.7 GB). The read-only loop mounts are unmounted and their mount directories removed; no loop device of this test remains.
- On rafiki: `~/mvclient-serval` (client config and staging, which keeps the FS5 mag as the one copy), `~/mvclient-serval-bin/magvault`, and `~/mvtest-serval-20261213/cards/FS5`.
- serve stays active; auto-backup off.

## Secret check

Before committing, every file added here (this report, the captures, the sample log and the hash lists) was searched with `grep -rnF -f` against a pattern file built on the box from the environment (mode 0600, shredded afterwards) holding the serval magvault password, the serval account password and the other stored passwords and token that were available. Result: **no match**. The files were also searched for `ghp_`, `PrivateKey`, `password=` and `PRIVATE KEY`: **no match** apart from this sentence, which names the patterns. The only IP addresses are LAN addresses (192.168.10.50), as in earlier reports.
