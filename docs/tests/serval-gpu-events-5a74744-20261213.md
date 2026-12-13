# Serval retest at 5a74744: GPU decoding, the events folder, first-run fixes (13 Dec 2026)

**Status: PASS.** No step hit a blocking FAIL. Every step ran, except the problem events in step 4, which were out of scope (NOT RUN). Proxies are faster on all three jobs. The 3-tier GPU route worked: two fallbacks happened, both for h264 4:2:2. Every event type in scope was written once with the right fields.

There are 9 findings. None blocks the run. The main ones are a wasted GPU attempt per 4:2:2 format per job (F1) and interlaced AVCHD being recorded as 50 fps (F2).

- **Server:** serval (192.168.103.251), Ubuntu, pool wildraid (mirror of YGJ84SWA and YGK4DNBA), GPU Radeon Pro WX 2100 on /dev/dri/renderD128.
- **Client: serihopper (192.168.103.248), not rafiki.** This was Wium's suggestion for this round. Serihopper is on the same office LAN as serval. The upload ran at 100 Mb/s instead of over the slow home tailnet.
  - Serihopper is Wium's jump box (for serilla). Its own sshd and authorized_keys were not touched, and it was not rebooted.
- **Commit under test:** 5a74744645e3fcd9b16d0e3a22fd2db703ee225c (PLAN: D32 revised …), built on serval with cargo build --release.
- **Baseline:** docs/tests/serval-first-run-7e19732-20261213.md.
- **Elever:** not used, not powered on. It stays off.
- **Times:** all times are SAST (UTC+2). Log lines and event files carry UTC (Z), kept as they are.
  - The run went from about 18:21 to 18:43 SAST. serve restarted at 18:28:44 SAST.

## Rules kept

- **Out of bounds, not touched:**
  - the float disks ZC20L911 and 314AKTRKFWCC
  - writes to wildraid's drives outside the magvault datasets
  - the OS SSD, outside /home/serval test files and the planned install paths
  - sshd and WireGuard on every host
  - elever and the production hosts
  - serilla
- **No zpool import in any form.** The only pool command that changed anything was zpool scrub wildraid (step 6).
- **Auto-backup is still off.** No sudo password popup appeared in the TUI.
- **No code changes.** The build is 5a74744 as fetched (a git bundle copied host to host).
- **Secrets:**
  - They went only through stdin (sudo -S).
  - None was put in a command argument, printed, or written to a file in the repo.
  - The secret check below passed before the commit.
- **Media path:** the FS5 card copy went from serval to serihopper over the LAN, host to host, never through the box.
  - The source was the read-only loop mount of the same card image.
  - The checksums match on both hosts (FS5.serval.sha = FS5.serihopper.sha, 24 files).
  - After the copy: cp -a to FS5-retest, then chmod 0755 on its 24 files.
- **File names:** no spaces. Drives are identified by serial (/dev/disk/by-id).
- **Shells:** none of Wium's shells or tmux sessions were touched. My own magvault tmux session rt was killed at the end; it was the only one.

## Slips

1. **path.conf append through tee (step 0).**
   - What happened: printf 'events: …' | sudo -u magvault tee -a path.conf appended nothing. sudo's stdin is the password pipe, so the printf data went nowhere.
   - Effect: path.conf was unchanged (same size 619 B, same mtime, empty diff against the backup). Nothing was written to it, the password included.
   - Fix: the line was then appended with sudo -u magvault sh -c 'printf … >> path.conf'. The diff now shows only line 16.
   - This is the same pattern as the authorized_keys slip in the first run.
2. **The password variable was overwritten (step 2 check).**
   - What happened: a helper script named a proxy path P, the same name as the variable that holds the sudo password.
   - Effect: four sudo calls sent that path string as the password and failed ("Authentication failed"). The four failures are in serval's auth log.
   - No secret was exposed. pam_faillock and pam_tally are not set up on serval (checked), so the account was not locked.
   - The next script used other names, and sudo worked first time.
   - Strictly, this breaks the "at most 2 attempts" rule: the real password was never wrong, but 4 failed authentications were logged.
3. **find ran in the wrong folder (step 3 check).**
   - What happened: cd into the new mag folder failed for user serval (expected: 2770 magvaultclient). The first find -mindepth 1 count then ran over /home/serval. It was read-only and harmless.
   - Fix: rerun with absolute paths under sudo. The step-3 figures come from the rerun.
4. **Events folder listing without sudo (step 2).**
   - What happened: one ls /srv/magvault/events ran without sudo and was refused.
   - This confirms the 2750 mode; it changed nothing. It was rerun with sudo.

## Results

| Step | Result | Evidence |
|---|---|---|
| 0 Backup, build, install | PASS | See "Step 0" below. |
| 1 Schema, events folder, group | PASS | See "Step 1". |
| 2 Requeue the 3 jobs on 5a74744 | PASS | See "Step 2". |
| 3 Ingest from serihopper | PASS | See "Step 3". |
| 4 Event files | PASS; problem events NOT RUN | See "Step 4". |
| 5 TUI | PASS, with screen findings F4–F7 | See "Step 5". |
| 6 End state, scrub, CRC, dmesg | PASS | See "Step 6". |

### Step 0: backup, build, install

**Backup:** /home/magvault/backup-20261213-pre5a74744/ holds:
- the old binary and helper
- config/ and etc-magvault/
- the unit file
- magvault.sqlite (integrity ok, schema 4)
- path.conf.pre-events
- magvaultclient_authorized_keys.pre-serihopper

**Snapshot:** wildraid/magvault/db@pre-5a74744, taken 18:21 SAST.

**Start state:**
- mags 20261127_ace0c607, 20261127_f695903c and 20150101_3687d233, all online
- 7 clips, all with proxy ready
- jobs 000f3106, eb1f8667 and dcc437a0 done
- schema_version 4
- serve pid 1469
- YGJ84SWA UDMA_CRC 246

**Build and install:**
- The new binaries are installed root:root 0755. Their sha256s match target/release (listed under "sha256s").
- path.conf has a new line 16: events: /srv/magvault/events.
- serve restarted at 18:28:44 SAST as pid 39076.
- sha256 of /proc/39076/exe = ffb71dbb…3c80f48, the same as /usr/local/bin/magvault.

### Step 1: schema, events folder, group

- The log has: 2026-12-13T16:28:45Z  INFO   events    event files for outside scripts are written to /srv/magvault/events.
- schema_version is 5, pragma integrity_check is ok, and the event_outbox table exists (count 0).
- serve created /srv/magvault/events as 2750 magvault:magvault.
- Group setup:
  - groupadd --system magvault-scripts created the group (gid 983).
  - chgrp gave the folder 2750 magvault:magvault-scripts.
  - The group stays empty (magvault-scripts:x:983:).
- sudo -u magvaultclient ls /srv/magvault/events gives "ls: cannot open directory '/srv/magvault/events': Permission denied" (rc 2).

### Step 2: the three jobs requeued on 5a74744

All three jobs are done, every proxy check passed, and proxy_status is still ready (11 of 11 clips by the end).

**Done lines:**
- 000f3106: 16:30:14Z "done: 1 clip(s) on the GPU (default-320p-gpu) in 3 s"
- eb1f8667: 16:31:31Z "done: 2 clip(s) on the GPU (default-320p-gpu) in 74 s; fell back: 1 decoded on the CPU"
- dcc437a0: 16:32:27Z "done: 4 clip(s) on the GPU (default-320p-gpu) in 52 s; fell back: 2 decoded on the CPU"

**Proxy checks (ffprobe on source and proxy, assets step2-proxy-ffprobe.txt):**
- Every proxy is h264 High, 568x320 (height 320, even width), yuv420p.
- The frame rate and frame count match the source on every clip.
- The audio streams and channel counts match: C0001 has 1×2ch; the FX6 3985 has 8×1ch and 3986 has 4×1ch; the FS5 MXF clips have 4×1ch; the MTS has 1×2ch.
- **One special case, the AVCHD 00000.MTS:**
  - It is interlaced 1080i (field_order tt).
  - ffprobe reports r_frame_rate 50/1 and 260 packets (one per field), but avg_frame_rate 25/1 and 130 decoded frames.
  - The proxy is 25/1 progressive with 130 frames. That matches the source frame for frame, so it counts as PASS.
  - See F2 for the 50 fps label.
- The MTS also has a subtitle stream, which the proxy does not carry (-map 0:v:0 -map 0:a?). That is as designed.

**Decode route from the captured ffmpeg arguments (assets ffargs_*.txt):**
- 000f3106 C0001 (h264 High 4:2:0 8-bit 1080p50) ran fully on the GPU: -hwaccel vaapi -hwaccel_output_format vaapi … scale_vaapi=w=568:h=320:format=nv12, h264_vaapi.
- eb1f8667:
  - PDTV-FX6_3985 (h264 High 4:2:2 Intra, yuv422p10le, 4K50) failed GPU decoding. It was then decoded on the CPU and scaled and encoded on the GPU: -vaapi_device … -vf format=nv12,hwupload,scale_vaapi.
  - PDTV-FX6_3986 (h264 High 4:2:0 8-bit, 4K50) decoded on the GPU.
- dcc437a0:
  - 00000.MTS and Clip0001.MXF (4K25 4:2:0) decoded on the GPU.
  - Clip0002.MXF (High 4:2:2 10-bit) failed GPU decoding, then went to CPU decode.
  - Clip0003.MXF (same format) went straight to CPU decode.
- No clip needed tier 3, the CPU profile: on_cpu_profile is 0 everywhere.

**Fallback WARNs, verbatim from serve's log:**

    2026-12-13T16:30:21Z  WARN   encoder   320p job eb1f8667 for 20261127_f695903c-12dc-4b78-bdad-6d8043aa8891: XDROOT/Clip/PDTV-FX6_3985.MXF (h264 High 4:2:2 Intra) failed with GPU decoding (ffmpeg exit 218: Impossible to convert between the formats supported by the filter 'graph -1 input from stream 0:0' and the filter 'auto_scale_0'); h264 High 4:2:2 Intra clips are decoded on the CPU from now on, still scaled and encoded on the GPU
    2026-12-13T16:31:42Z  WARN   encoder   320p job dcc437a0 for 20150101_3687d233-62b8-49d2-8180-e01d11ba6647: PRIVATE/XDROOT/Clip/Clip0002.MXF (h264 High 4:2:2) failed with GPU decoding (ffmpeg exit 218: Impossible to convert between the formats supported by the filter 'graph -1 input from stream 0:0' and the filter 'auto_scale_0'); h264 High 4:2:2 clips are decoded on the CPU from now on, still scaled and encoded on the GPU
    2026-12-13T16:36:13Z  WARN   encoder   320p job 42233a5b for 20150101_3e6c5b1f-7e90-4c44-8084-08675c3c827a: PRIVATE/XDROOT/Clip/Clip0002.MXF (h264 High 4:2:2) failed with GPU decoding (ffmpeg exit 218: Impossible to convert between the formats supported by the filter 'graph -1 input from stream 0:0' and the filter 'auto_scale_0'); h264 High 4:2:2 clips are decoded on the CPU from now on, still scaled and encoded on the GPU

The third WARN is from the step-3 job.

#### Performance against the first run (7e19732)

How the figures were measured:
- **Sampler:** a sample about every 2.3 s (assets samples_step2.log and samples_step3.log). The ffmpeg CPU figure is per process, so 100% is one core.
- **fps:** frames divided by the job's seconds, counted as the first run counted them.
  - The FS5 count of 980 uses the MTS packet count (260). With its true 130 frames, the count is 850, which gives 16.3 fps now and 11.3 fps then.

| Job | Clips | First run | Now | Speed-up | ffmpeg CPU avg / max | CPU us / idle | gpu_busy avg / max | ffmpeg RSS max | Route now | What fell back |
|---|---|---|---|---|---|---|---|---|---|---|
| 000f3106 A7 III 1080p50 | 1 (192 frames) | 9 s, ~21 fps | **3 s, 64 fps** | 3.0× | 98% / 100% | 26% / 53% | 0 / 0 | 58 MB | full GPU (tier 1) | nothing |
| eb1f8667 FX6 4K50 | 2 (548 frames) | 104 s, ~5.3 fps | **74 s, 7.4 fps** | 1.4× | 159% / 178% | 86% / 7% | 0 / 8 | 596 MB | 3986 tier 1; 3985 tier 2 | 3985 (4:2:2 Intra 10-bit) decoded on the CPU |
| dcc437a0 FS5 mixed | 4 (980 packets) | 75 s, ~13 fps | **52 s, 18.8 fps** | 1.4× | 144% / 178% | 81% / 10% | 1 / 25 | 209 MB | MTS and Clip0001 tier 1; Clip0002 and Clip0003 tier 2 | Clip0002 and Clip0003 (4:2:2 10-bit) decoded on the CPU |
| 42233a5b FS5, step 3 | 4 (980 packets) | n/a | **53 s, 18.5 fps** | n/a | 147% / 178% | 83% / 7% | 1 / 18 | 218 MB | same as dcc437a0 | same as dcc437a0 |

What the figures show:
- **The 4:2:2 clips set the pace.** The CPU-decode stretches pin both cores (us 93–95%).
  - In eb1f8667, PDTV-FX6_3985 alone took about 66 s, roughly 4 fps.
  - Its GPU-decoded sibling, 3986 (280 frames of 4K), took about 4 s.
- **gpu_busy stays near 0 even when the whole pipeline runs on the card.** The counter does not measure the media engine (F3).
- **Memory:** available memory never went below 1.9 GB.
  - Swap stayed at 0 in step 2. It reached 5 MB during the step-3 ingest plus encode.

### Step 3: ingest from serihopper (assets step3-client-ingest.txt, step3-modes.txt)

**Client setup on serihopper:**
- binary: ~/mvclient-serval-bin/magvault, sha256 ffb71dbb…, the same build as serval
- config: ~/mvclient-serval/config, modelled on rafiki's
- key: a new ed25519 key ~/.ssh/magvault_dit-serihopper, enrolled in magvaultclient's authorized_keys with restrict,command="… gate … --client serihopper"
- ffprobe: there was none on serihopper, so a static ffprobe 7.0.2 goes in ~/mvclient-serval-bin/ and the client config points to it

**Command and output:**
- The command was magvault ingest ~/mvtest-serval-20261213/cards/FS5-retest --project ServalTest --yes --force, run under nice and ionice.
- 18:35:09 to 18:36:05 SAST, 55.8 s in total:
  - local staging at about 125 MB/s
  - the server rsync at about 11.6 MB/s, 20 s for 232 MB
- The output ends with "ingested 20150101_3e6c5b1f-7e90-4c44-8084-08675c3c827a … server  committed".
- status prints "server   ready (magvaultclient@192.168.103.251): uploads are verified and committed" and "pending  none: every mag is on the server".
- There was no rsync or rrsync refusal.
- About --force: this client had never ingested FS5, so the card was not in its dump ledger. The flag was passed as asked, but it changed nothing.
- The ingest raised the requirements WARN ("frame rate mixed: 25 fps, 50 fps (project requires 25 fps)"). See F2.

**On serval, in the new mag folder (find -mindepth 1):**
- folders: 13 × "2770 magvaultclient:magvault-spool"
- files: 27 × "660 magvaultclient:magvault-spool"
- the top folder: 2770 magvaultclient:magvault-spool
- No exceptions.

**Hashes:** all 24 card files match serihopper's card copy (assets FS5.serihopper.sha and step3_server.sha). The other 3 files are written by magvault: magcard.txt and two ascmhl files.

**The mag's own 320p job, 42233a5b:**
- It started at 16:36:04Z and logged "done: 4 clip(s) on the GPU (default-320p-gpu) in 53 s; fell back: 2 decoded on the CPU".
- The proxy checks pass (assets step3-proxy-ffprobe.txt), and all 4 clips are ready.

### Step 4: event files (assets events/)

All 7 files follow the expected pattern:
- name YYYYMMDDTHHMMSSZ-<8-digit seq>-<event>.txt
- -rw-r----- magvault:magvault-scripts, in the 2750 folder
- first four lines: format: magvault-event/1, seq:, event:, at:
- seq runs 1 to 7 with no gaps
- event_outbox was 0 after step 2, after step 3, after the logging press, after the export and at the end

| seq | event | Fields checked |
|---|---|---|
| 1 | proxies-done | job 000f3106…, job_kind 320p, proxies_path …/proxies/db/20261127_ace0c607…, clips 1, seconds 3, decoded_on_cpu 0, on_cpu_profile 0 |
| 2 | proxies-done | job eb1f8667…, clips 2, seconds 74, decoded_on_cpu 1, on_cpu_profile 0 |
| 3 | proxies-done | job dcc437a0…, clips 4, seconds 52, decoded_on_cpu 2, on_cpu_profile 0 |
| 4 | mag-committed | project ServalTest, project_kind real, clips 4, files 24, bytes 231990507, mag_path /srv/magvault/mags/20150101_3e6c5b1f…, by serihopper@serihopper |
| 5 | proxies-done | job 42233a5b…, clips 4, seconds 53, decoded_on_cpu 2, on_cpu_profile 0 |
| 6 | mag-logged | mag_path …/20150101_3e6c5b1f…, by magvault |
| 7 | export-started | export ServalRetest, export_path /srv/magvault/bins/ServalRetest, clips 1, cold_pulls 0, by magvault |

- Every proxies-done file matches its done line: seconds, decoded_on_cpu and on_cpu_profile all agree.
- Problem events: NOT RUN (out of scope).

### Step 5: TUI (tmux session as magvault, 150x42; captures in assets cap-*.txt)

- **Dashboard (cap-dashboard-150x42.txt):** no "Phase 2" note. It shows "serve alive", 1 open real project, 0 jobs queued.
- **Encoder during eb1f8667 (cap-encoder-running-150x42.txt):**
  - It shows the active job, its progress (1%, 0/2 clips) and the finished list.
  - The side panel shows a finished job, not the active one. See F5.
- **Logging (cap-logging-mags-150x42.txt, cap-logging-marked-complete-150x42.txt, cap-logging-c-again-150x42.txt):**
  - First `c` on the step-3 mag: "✓ done", status line "logging of … marked complete", one mag-logged event (seq 6).
  - Second `c`: "marked open again" (log-reopen), and no event, as required.
  - The mag is now open for logging again. See F4.
- **Library (cap-library-*.txt):**
  - Navigation: ServalTest → 20150101_3e6c5b1f → 00000.MTS → `a` brings up the export name popup. No export existed, so its list was empty.
  - Typing ServalRetest and Enter gives "export ServalRetest created … added (1 clip(s))".
  - `e` gives "export ServalRetest started: 1 warm clip(s) (the media copy comes later)".
  - The bottom line reads "Export list   warm 1   cold 0   pulling 0" at both 150x42 and 120x36.
  - One export-started event (seq 7) has export_path /srv/magvault/bins/ServalRetest and cold_pulls 0.
  - bins/ServalRetest holds exportcard.txt and exportcard.txt.backup.
  - At 120x36 the screen still works; see F6 for truncation.
- **Logs viewer (cap-logs-150x42.txt, cap-logs-filter-events-150x42.txt):**
  - The module filter lists `events`.
  - Filtering on it (m pressed 3 times) leaves only the 16:28:45 events line. See F8.
- sudo -u magvault cat /home/magvault/.config/magvault/config-dir prints /home/magvault/config.

#### Screen review

- **Dashboard:** clean and current. No stale "Phase 2" text.
- **Encoder:**
  - Progress is readable.
  - The side panel defaults to a finished job.
  - Long mag names and output paths wrap in the middle of the UUID.
  - "done 2026-12-13T1" is cut off in the finished list.
  - Nothing shows that the active clip is CPU-decoded (F5).
- **Logging:** clear. "✓ done" fits in the mags list (the folder name is shortened). The footer shows `c done`, and the hint under the list changes to "c  open logging again".
- **Library:**
  - The export list explains the next step ("e starts the export. Cold clips create a cold-pull request…").
  - At 120x36, clip paths are cut to "PRIVATE/AVCHD/BDMV/STREA…" and "the media copy comes in a later pas" loses its last letter (F6).
- **Bottom status line:** the last action's message stays from screen to screen. For example, Library's "export ServalRetest started" was still shown on the Logs screen (F7).

### Step 6: end state, scrub, CRC, dmesg (assets step6-end-state.txt)

**Left in place:**
- project ServalTest with 4 mags and 11 clips, all ready
- the ServalRetest export (DB row and bins/ServalRetest)
- /srv/magvault/events (2750 magvault:magvault-scripts) with its 7 files
- path.conf line 16
- the empty magvault-scripts group
- the snapshot db@pre-5a74744
- the backup folder
- the test files under /home/serval/mvtest_20261213/retest

**Removed:** my own tmux session rt was killed, and the read-only loop mount /mnt/mvt-FS5 was unmounted and its folder removed.

**Checks:**
- **serve:** still pid 39076 (since 18:28:45 SAST). /proc/39076/exe is ffb71dbb… as before.
- **Database:** schema 5, integrity ok, event_outbox 0, 4 jobs done.
- **zpool scrub wildraid:** 18:42:23 to 18:42:30 SAST, "repaired 0B in 00:00:07 with 0 errors". The pool is ONLINE with 0/0/0 errors.
- **Drives:**
  - YGJ84SWA UDMA_CRC_Error_Count is 246, the same as the baseline. Reallocated 0, pending 0, temperature 37 °C.
  - YGK4DNBA CRC 0, reallocated 0, pending 0.
- **dmesg:**
  - SATA: 0 hits for interface fatal, hard resetting, link down, I/O error or failed command. All 4 links are up at 3.0 Gbps.
  - amdgpu: one line, from boot (15:24 SAST, before this run): "[drm] Failed to setup vendor infoframe on connector DP-2: -22". It is display-only and harmless.
  - No amdgpu errors during the encodes.

**Serihopper, left in place:**
- ~/mvclient-serval-bin/ (magvault, ffprobe)
- ~/mvclient-serval/config
- the key ~/.ssh/magvault_dit-serihopper
- the known_hosts entry for 192.168.103.251
- ~/mvtest-serval-20261213/cards/FS5 and FS5-retest, 2 × 232 MB
- the staging copy in ~/mvclient-serval/staging (232 MB). Magvault keeps it until a second backup exists.

All of it can be deleted when no longer needed.

## Findings

1. **Each job wastes one GPU attempt per 4:2:2 format.**
   - The WX 2100 (Polaris UVD) cannot decode h264 4:2:2 or 10-bit. Each job still tries the GPU first and fails with ffmpeg exit 218 after about 4 s, then falls back.
   - This happened 3 times today. The WARN repeats on every job, so it reads as a fault when it is a fixed limit of the card.
   - *Fix:* decide the decode route before the first try. Use the ffprobe pix_fmt and profile (yuv422p*, or 10-bit with no VAProfile for it in vainfo) to go straight to tier 2. Or remember per device which formats failed (a small table, or the encoder settings) so later jobs skip the failing try. Log the first one as INFO "decoded on the CPU (card has no 4:2:2 decoder)".
2. **Interlaced AVCHD is recorded and checked as 50 fps.**
   - 00000.MTS is 1080i at 25 frames per second (field_order tt, avg_frame_rate 25/1, 130 frames). Magvault takes r_frame_rate (50/1), so:
     - the Logging and Library player panes show "1920x1080 · 50 fps"
     - the ingest requirements check warns "frame rate mixed: 25 fps, 50 fps (project requires 25 fps)", on the client and again on the server
   - The proxy is 25p with 130 frames, which is right frame for frame. But it is flagged progressive and is not deinterlaced (scale_vaapi only), so it will likely show combing.
   - *Fix:*
     - In probe, use avg_frame_rate and field_order. Show and store interlaced material as "25i" (or 50i, with the field rate noted). Compare 25i as 25 fps against the project requirement.
     - For interlaced sources, add deinterlace_vaapi (tier 1) or bwdif/yadif (tiers 2 and 3) to the proxy filter.
3. **gpu_busy is not a useful counter for VAAPI work.**
   - /sys/class/drm/card*/device/gpu_busy_percent stayed at 0–25% while all the decoding, scaling and encoding ran on the card. That file measures the graphics engine, not UVD/VCE.
   - *Fix (testing guidelines and sampler):* sample the media engine instead, for example with amdgpu_top --json or radeontop's uvd/vce columns, or the debugfs amdgpu_pm_info "UVD/VCE" state. Report "route from ffmpeg args" as the main evidence.
4. **A second `c` in Logging reopens the mag.**
   - It is a toggle: "marked open again", logged as log-reopen, no event. This meets the test ("no event"), but a double press undoes "complete" without asking, and the mag is now open again.
   - *Fix:* ask before reopening ("Reopen logging of …? y/N") or give reopen its own key. The hint under the list already reads "c  open logging again", which helps.
5. **The Encoder screen side panel shows a finished job while a job runs.**
   - "Selected job" showed dcc437a0 (done) while eb1f8667 was active.
   - Mag names and output paths wrap mid-UUID, and the finished-list time is cut to "done 2026-12-13T1".
   - Nothing shows that the active clip is decoded on the CPU.
   - *Fix:*
     - Select the active job by default.
     - Shorten long names with an ellipsis instead of wrapping.
     - Show HH:MM for done times today.
     - Add a "decode: GPU / CPU (format)" line for the running clip and "fell back: N" for finished jobs.
6. **Truncation in the Library at 120x36.**
   - Clip paths are cut to "PRIVATE/AVCHD/BDMV/STREA…".
   - The export pane says "the media copy comes in a later pas", with the last letter lost and no ellipsis.
   - *Fix:* show the clip's base name (00000.MTS) with the folder dimmed or in a tooltip line. Wrap or ellipsize the help text in the export pane.
7. **The bottom status message carries over between screens.**
   - Logging's "marked open again" was still shown in the Library, and Library's "export ServalRetest started" on the Logs screen.
   - *Fix:* clear the status line when the screen changes, or after a few seconds.
8. **The `events` log module has only the startup line.**
   - The 7 published event files left no trace in the log, so the Logs viewer filtered on `events` shows a single line.
   - *Fix:* log one DEBUG (or INFO) line per published file ("event 7 export-started written: <file>"), plus a WARN when publishing fails or the outbox backs up.
9. **No ffprobe on a fresh client host.** Serihopper (Ubuntu 26.04) had no ffprobe, so a static ffprobe had to be put beside the client binary and set in magvault.conf.
   - *Fix:* have the client say at the first ingest (or in status) that ffprobe is missing and which magvault.conf key sets it. Mention it in the client install notes.

## sha256s

| What | sha256 |
|---|---|
| Old /usr/local/bin/magvault (7e19732, in the backup) | 3064a1b3…ec4a44 |
| Old /usr/lib/magvault/magvault-helper (in the backup) | 57522880…ec47a7 |
| New /usr/local/bin/magvault (5a74744) = target/release/magvault = /proc/39076/exe = serihopper ~/mvclient-serval-bin/magvault | ffb71dbb0f14292777352a281ea669b1e832a80d772e9c228b13d679c3c80f48 |
| New /usr/lib/magvault/magvault-helper (5a74744) | ab609f13e04435d0f5fa678ab1b0e1119e01cb4ead5676f9d0858e26e4a0b0ba |
| FS5 card image Sony-PXW-FS5.img (unchanged since the first run) | 6e81f60d… |
| serihopper static ffprobe 7.0.2 | 4f231a19… |

- **Backup:** serval /home/magvault/backup-20261213-pre5a74744/
- **ZFS snapshot:** wildraid/magvault/db@pre-5a74744. The older @pre-7e19732 and @pre-78837b2 are kept.

## Secret check

Done before the commit:
- A 0600 pattern file outside the repo was built from every set password variable and MAGVAULT_GH_TOKEN, then shredded afterwards.
- grep -rnF -f ran over this report and its assets folder: 0 hits.
- A shape check (ghp_, github_pat_, PRIVATE KEY, PrivateKey, password=) found 0 hits, apart from this line naming the patterns.
