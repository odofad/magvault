# Serval close-out at 9b5eca9: the 5a74744 fixes, the producer refusal, a mirror zmag

**Status: PASS with two non-blocking FAILs (C04: the second FX6 run was not faster; C05: the MTS proxy has 127 of 130 frames, and combing could not be judged on black footage).** Every other step passed, including the mirror zmag (create, wrong password, copy, eject, import).

- **Server:** serval (192.168.103.251), pool wildraid (mirror of YGJ84SWA and YGK4DNBA). **Client:** serihopper (192.168.103.248).
- **Commit under test:** 9b5eca9 (main; main has not moved past it). **Baseline:** docs/tests/serval-gpu-events-5a74744-20261213.md.
- **Run:** 15 Dec 2026 23:54 UTC to 16 Dec 00:39 UTC (16 Dec 01:54 to 02:39 SAST), by Grok Bot with the LLM runner on goofy (odofad/database llm_runner at 0c20425) checking every step it can read.
- **Times:** log lines and event files carry UTC (Z).
- **Wium's yes for step 3:** given in chat in this session ("if its on serval you can wipe at your own leasure.") before C14 started.

## Rules kept

- Out of bounds, not touched: wildraid's drives, sshd, WireGuard, elever, production hosts. The OS SSD was changed only by the producer setup the test asks for (step 2 below), the acl package and test files under /home/serval/.
- No zpool import of a pool by hand; the only import was the Zmag manager's i. **Slip:** one diagnostic script ran `sudo zpool import` with no arguments (the form that only lists importable pools; output discarded) after the eject. It imported nothing (zpool list showed only wildraid before the TUI import). Recorded here as a slip; it should not have been in the script.
- Auto-backup stayed off. The zmag stays imported at the end.
- The spares ZC20L911 and 314AKTRKFWCC were written only in C14, after Wium's yes. Serial and WWN were checked by script just before each Enter (sda = ZC20L911 0x5000c500a280b904, sdc = 314AKTRKFWCC 0x5000039aabb80159).
- Passwords went only into magvault's sudo popup (pasted from a tmux buffer that was deleted at once; the temp file was shredded). Script sudo used one variable (MV_SUDO_PW), checked once with sudo -k -S true. magvault's password was refused once on purpose (the wrong-password check); there were no other failed logins.

## Results

| Step | What | Result | Verdict from |
|---|---|---|---|
| C00 | Backup and snapshot db@pre-9b5eca9 | PASS | runner checks |
| C01 | Build, install, restart serve, serihopper binary, sha256s, spares | PASS | runner checks |
| C02 | Start state | PASS | runner checks |
| C03 | F1: first FX6 requeue, one INFO line, no WARN | PASS | runner checks |
| C04 | F1: second requeue, no new line, CPU decode from the start, about 4 s faster | **FAIL (non-blocking)**: 78 s both times | runner checks |
| C05 | F2: FS5 requeue, deinterlace_vaapi, proxy 25/1 · 130 frames · progressive, still | **FAIL (non-blocking)**: 127 frames; still not judgeable | runner checks + person |
| C06 | F2: FS5 ingest again (--force): 25/1i, warning line | PASS | runner checks |
| C07 | F2 25i in Logging; F6 Library at 120x36 | PASS | runner checks |
| C08 | F4 reopen asks; F7 status line | PASS | person + runner checks |
| C09 | F5 Encoder during a job | PASS (finding 6) | person |
| C10 | F8 one log line per event file | PASS | runner checks |
| C11 | F9 ffprobe missing line on serihopper | PASS | person |
| C12 | Producer setup (phase2.md Setup 1-5) | PASS (see notes) | runner checks |
| C13 | Producer refusals | PASS | person + runner checks |
| C14 | Mirror zmag on ZC20L911 + 314AKTRKFWCC | PASS (findings 7, 8) | person + runner checks |
| C15 | Scrub, CRC, dmesg | PASS | runner checks |
| C16 | End state | PASS | runner checks |

C04 and C05 are non-blocking under testing guidelines §10: they concern speed and the proxy only, with no risk to data, and the later steps do not depend on them.

## Evidence

### 0. Before

- Backup: /home/magvault/backup-20261216-pre9b5eca9/ (binaries, unit, config, magvault.sqlite via sqlite3 .backup). Snapshot wildraid/magvault/db@pre-9b5eca9 (listed by the runner at 23:56:15 UTC).
- Build: 9b5eca9 fetched from a git bundle into /home/magvault/magvault, cargo build --release. Installed with install -m 0755. serve restarted at 00:00:09 UTC (ActiveEnterTimestamp 00:00:10, PID 710160).
- Start state (C02, runner checks): all clips ready, event_outbox 0, wildraid ONLINE, no zmag pool imported.

      NAME SERIAL       WWN                 SIZE TYPE
      sda  ZC20L911     0x5000c500a280b904  1.8T disk
      sdc  314AKTRKFWCC 0x5000039aabb80159  1.8T disk

### 1. The 5a74744 fixes

**F1 (C03, C04).** First requeue of eb1f8667 (00:02:11), the one INFO line, verbatim:

    2026-12-16T00:02:16Z  INFO   encoder   the GPU cannot decode h264 High 4:2:2 Intra (XDROOT/Clip/PDTV-FX6_3985.MXF in 20261127_f695903c-12dc-4b78-bdad-6d8043aa8891: ffmpeg exit 218: Impossible to convert between the formats supported by the filter 'graph -1 input from stream 0:0' and the filter 'auto_scale_0'); h264 High 4:2:2 Intra clips are decoded on the CPU, still scaled and encoded on the GPU, until serve restarts

No "failed with GPU decoding" WARN. Second requeue (00:04:42): no new line (count stays 1); the first ffmpeg seen for PDTV-FX6_3985 is `-vaapi_device /dev/dri/renderD128 … -vf format=nv12,hwupload,scale_vaapi=w=568:h=320:format=nv12` with no -hwaccel (ffargs-C04.txt). Done lines:

    2026-12-16T00:03:30Z  INFO   encoder   320p job eb1f8667 for 20261127_f695903c-12dc-4b78-bdad-6d8043aa8891 done: 2 clip(s) on the GPU (default-320p-gpu) in 78 s; fell back: 1 decoded on the CPU
    2026-12-16T00:06:01Z  INFO   encoder   320p job eb1f8667 for 20261127_f695903c-12dc-4b78-bdad-6d8043aa8891 done: 2 clip(s) on the GPU (default-320p-gpu) in 78 s; fell back: 1 decoded on the CPU

**Not faster.** From the sampled ffmpeg lines: in C03 the GPU try on 3985 ran 00:02:14.1 to 00:02:16.3 (about 2.8 s to the CPU retry) and 3985 took 73 s to the start of 3986; in C04, 3985 decoded on the CPU from 00:04:44.9 and 3986 started at 00:05:57.6 (72.6 s). The saved try (about 3 s) is within the run-to-run spread of the CPU decode, so the job time did not change. The fix itself works (once per format, CPU from the start); the "about 4 s faster" expectation does not show on serval.

**F2 (C05).** Requeue of dcc437a0: the ffmpeg line for 00000.MTS contains `-hwaccel vaapi … -vf deinterlace_vaapi=rate=frame,scale_vaapi=w=568:h=320:format=nv12` (ffargs-C05.txt). The proxy:

    field_order=progressive
    avg_frame_rate=25/1
    nb_read_frames=127

The source has 130 frames (25/1, field_order tt, 5.1 s); the proxy lacks 3 (proxy duration 5.2 s). The 5a74744 proxy had 130. Likely the VAAPI deinterlacer's reference frames at the start or end of the clip (finding 1).

The still (`ffmpeg -ss 2 -i <proxy> -frames:v 1`, still-c05-fs5-00000-mts-proxy-ss2.png) is black: the source clip itself is lens-cap black (luma max 31 to 35 of 255 over the whole clip; the proxy is a flat 24). There are no moving edges, so combing cannot be judged on this card. The person's verdict was FAIL ("not judgeable") because the runner takes only PASS or FAIL; it is not a seen defect (finding 2).

**F2 (C06).** Ingest from serihopper with --force: mag 20150101_80148198-e85e-4c12-aff6-963fe351f86e, committed 00:14:23, its 320p job done in 61 s. The requirement warning line on the client, verbatim:

      WARNING     Camera footage does not meet project requirements. (frame rate mixed: 25 fps, 50 fps, 25i (project requires 25 fps)). Not a hard stop; logged to the project.

and in serve's log:

    2026-12-16T00:14:23Z  WARN   project   project ServalTest: Camera footage does not meet project requirements. Mag 20150101_80148198-e85e-4c12-aff6-963fe351f86e: frame rate mixed: 25 fps, 50 fps, 25i (project requires 25 fps)

The MTS is now counted as 25i. "50 fps" stays because Clip0002 and Clip0003 really are 50/1 (database: 00000.MTS 25/1i, Clip0001 25/1, Clip0002 50/1, Clip0003 50/1). Logging shows "1920x1080 · 25i · 0:05" at both sizes (runner/cap-c07-logging_mts-*).

**F4 (C08).** On the C06 mag: c, "logging of 20150101_80148198-… marked complete"; c again shows "Open the logging of 20150101_80148198-e85e-4c12-aff6-963fe351f86e again?" / "It is no longer marked complete until it is signed off again (c)."; n leaves it complete; c then Esc leaves it complete; c then y gives "marked open again" and a log-reopen line; c marks it complete again.

**F5 (C09).** With eb1f8667 running, the side panel selects the running job; mag, project and output path end in … without wrapping; finished jobs show "done 00:23" today and "done 13/12 16:36" for older days; after ↓ the selection stays on the moved row (still there 4 s later), and ↑↑ returns to the running job. The side panel's Encoder line does wrap: "GPU · default-320p-gpu ·" / "/dev/dri/renderD128" (finding 6).

**F6 (C07).** Library at 120x36, C06 mag: the deep clip shows as "…HD/BDMV/STREAM/00000.MTS" (cut on the left, file name kept; the export list shows "…ATE/AVCHD/BDMV/STREAM/00000.MTS"). The test's "…STREAM/00000.MTS" is that same cut at a narrower width: cut_left keeps as much of the end as fits. The player note wraps ("Playback comes in a later pass" / "(mpv on the 320p proxy)"). The export note "the media copy comes in a later pass" only shows while an export is open, and no export was opened in this run, so that wrap was not seen.

**F7 (C08).** After "logging of … marked complete", Esc to the Dashboard and l to the Library: the status line is empty on both.

**F8 (C10).** 10 event files were written on 16 Dec and there are 10 `INFO events event N <event> written: <file>` lines, one each. For example:

    2026-12-16T00:03:32Z  INFO   events    event 8 proxies-done written: 20261216T000330Z-00000008-proxies-done.txt
    2026-12-16T00:33:58Z  INFO   events    event 18 zmag-copy-done written: 20261216T003356Z-00000018-zmag-copy-done.txt

The runner counted 10 = 10 after C13. The zmag-copy-done file came later (event 18); its log line is the one above.

**F9 (C11).** With the ffprobe: line commented out, `magvault status` on serihopper:

    ffprobe  missing: ffprobe not found (not on PATH, no `ffprobe:` in magvault.conf, not in /usr/bin, /usr/local/bin, /snap/bin): frame rate, resolution, GOP and clip times are not read; project requirements cannot be checked. Install the ffmpeg package (sudo apt install ffmpeg) or set `ffprobe: <path>` in magvault.conf

After the restore the file is byte-identical (sha256 5611e2c1…) and the ffprobe line is gone from status.

### 2. Producer refusal

Setup (phase2.md "Setup" 1-5, c12-producer-setup.txt):
1. The magvault-producer account and group already existed (from 12 Dec), with magvault in the group.
2. Wrote /etc/magvault/config-dir (/home/magvault/config): it was missing, so the producer had no config. Set group magvault-producer and g+rX on /etc/magvault and /home/magvault/config, and `setfacl -m g:magvault-producer:x /home/magvault`. This needed the acl package, installed with `sudo NEEDRESTART_MODE=l apt-get install acl`.
3. Database: group magvault-producer, db 2750, magvault.sqlite 0640.
4. .producer 3770 and .producer-results 2750, group magvault-producer.
5. Restarted serve at 00:28:38. Its Groups line includes 1003 (magvault-producer).

Step 3 removed the runner account's (llmtest) read access to the database, which until then came from 0644. To keep the runner's read-only checks working, the operator added `setfacl -m u:llmtest:rx /srv/magvault/db` and `u:llmtest:r` on magvault.sqlite. These are read-only ACLs and give llmtest no access to the spools (finding 9).

As magvault-producer: `magvault projects` lists "c3699b90-…  ServalTest  requires 25 fps  · 5 warning(s) in the project log".

Refusals, verbatim:

    $ magvault encoder pause
    error: refused by serve: Encoder actions are for the admin (the account serve runs as); the producer has the Project manager only

    2026-12-16T00:29:41Z  WARN   encoder   encoder-pause by magvault-producer refused: Encoder actions are for the admin (the account serve runs as); the producer has the Project manager only

A symlink `.incoming/.producer/560b99db-6f31-4817-acc3-c1fa110978cf.req` was placed, pointing to a valid create request (name Closeout_Symlink_Test) in the producer's home:

    2026-12-16T00:30:17Z  WARN   project   request 560b99db-6f31-4817-acc3-c1fa110978cf refused: not a plain request file (a link); refused

Its result file: "status: refused / message: not a plain request file (a link); refused". Nothing was applied: no Closeout_Symlink_Test project was created.

### 3. Mirror zmag

- Zmag manager n lists exactly the two spares as raw drives (wildraid "not a zmag, ignored"). Marked: "[x] sda ST2000NM0… ZC20L911 2.0 TB raw" and "[x] sdc TOSHIBA M… 314AKTRKFWCC 2.0 TB raw".
- The confirm pane shows "layout [mirror]" and "2 drives · 1 may fail · about 1.9 TB usable", role "[primary]", name zmag-02, and "[!] Drives sda sdc will be erased. This cannot be undone." Both drives are 2000398934016 bytes, so there is no mixed-sizes line. Captured at 150x42 and 120x36.
- Wrong password: the notice "Create zmag-02 (primary, mirror) from sda sdc did not run" / "sudo did not accept the password; nothing was run". The log line is `2026-12-16T00:32:25Z  WARN   zmag      Create zmag-02 (primary, mirror) from sda sdc by magvault failed: sudo did not accept the password; nothing was run`; no pool, no labels.
- Right password: `00:33:05Z INFO zmag Create zmag-02 (primary, mirror) from sda sdc by magvault: zmag-02 created and mounted; serve lists it within a few seconds`, then `00:33:07Z INFO zmag zmag-02 (primary) seen for the first time, mounted at /mnt/zmags/zmag-02`.
- zpool status -P: mirror-0 with /dev/disk/by-id/wwn-0x5000c500a280b904-part1 and /dev/disk/by-id/wwn-0x5000039aabb80159-part1, ONLINE.
- zfs get on zmag-02: recordsize 1M, compression lz4, atime off, magvault:type zmag, magvault:role primary, setuid/devices/exec/sharenfs/sharesmb off, all local. It is mounted at /mnt/zmags/zmag-02 (nosuid,nodev,noexec,noatime) and owned by magvault:magvault.
- Copy of the A7 III mag (20261127_ace0c607, Sony A7 III, 97.6 MB) with c:

      2026-12-16T00:33:56Z  INFO   zmag      20261127_ace0c607-94df-4398-af41-b57cb3505087 copied to zmag-02 and verified (copy 1)
      2026-12-16T00:33:58Z  INFO   events    event 18 zmag-copy-done written: 20261216T003356Z-00000018-zmag-copy-done.txt

  Placement 32beb736…: copy_number 1, status complete. The event file has copies: 1.
- Eject with x: `00:34:55Z INFO zmag Eject zmag-02 by magvault: zmag-02 ejected; its drives can be removed`. The pool was gone, and the contents pane showed "zmag-02 primary · not plugged in · last seen 2026-12-16". Both drives still carried their zfs_member label zmag-02, and the new-zmag screen offered "no raw drives".
- Import with i: `00:36:23Z INFO zmag Import the zmags on the attached drives by magvault: zmag-02: imported`. zmag-02 is ONLINE and mounted again with the mag on it, and the copy still counts (copies 1, placement complete). That is the only import log line (finding 8).
- End state: zmag-02 stays imported; auto-backup off.

### 4. After

- Scrub of wildraid: "scrub repaired 0B in 00:00:09 with 0 errors on Wed Dec 16 00:38:24 2026", ONLINE, no known data errors.
- YGJ84SWA UDMA_CRC_Error_Count 246 (baseline 246, unchanged); YGK4DNBA 0. Both drives have no reallocated, pending or uncorrectable sectors.
- dmesg: no SATA or amdgpu errors since boot (13 Dec). Only the boot-time notes remain: ata5.01 limited to UDMA/33 (40-wire cable, the optical/OS port), and amdgpu "Failed to setup vendor infoframe on connector DP-2: -22".
- End state: serve active, PRAGMA integrity_check ok, event_outbox 0, no err-priority journal entries for serve today (journalctl -p err: "-- No entries --"). The last event file is event 18 (zmag-copy-done).
- Serihopper: the client, its key and ffprobe stay in place. The FS5 test card copies (~/mvtest-serval-20261213/cards/FS5-retest) were left in place for Wium to delete or keep.

## Screen review

Every capture was read (index in assets/serval-closeout-9b5eca9-20261216/index.md).
- Header: "serve alive" and "serve down: not running" read like a typo of "server" (finding 10).
- Runner captures (llmtest · producer) always say "serve down: not running", because llmtest cannot read serve's alive file. A producer that is not in the spool group sees a false "down" (known; finding 9).
- Encoder side panel: the Encoder device line wraps (finding 6).
- Zmag confirm: the erase warning names drives by sdX only (finding 7).
- Zmag two-pane: after the copy finished, the bottom status line still said "copy … queued: rsync of the whole mag, then a hash check", while the copy pane said "last: … done" (finding 11).
- Logging: "c mark mag complete" works with 0 of 4 clips logged; there is no warning that nothing was logged (finding 12).

## Findings

1. **The interlaced MTS proxy has 127 of 130 frames** (F2). The source has 130 decoded frames and the proxy 127, with deinterlace_vaapi=rate=frame. The 5a74744 proxy (no deinterlacer) had 130. *Fix:* check the first and last frames through deinterlace_vaapi (it holds reference frames); flush it at the end, or try `deinterlace_vaapi=rate=frame:auto=1` with a frame-count check against the source in the test suite.
2. **The FS5 test card cannot show combing.** 00000.MTS is lens-cap black (luma about 31 of 255), so the F2 still is all black. *Fix:* add a short interlaced clip with motion to the test cards, so F2's combing check can be judged.
3. **F1's "about 4 s faster" does not show on serval.** The failed GPU try costs about 2.8 s, and the CPU decode of the 4K 4:2:2 clip varies by more than that from run to run (both runs 78 s). *Fix:* none in code. In the test, judge F1 by the arguments and the log line, not by job time, or measure the clip's decode time itself.
4. **The runner's close-out plan needed six corrections** before its checks matched serval (all in assets/runner/plan-operator-edits.diff): a fixed log file (no log since 13 Dec, so {{latest_log}} picked 2026-12-13.log); the proxy path (there is no default-320p-gpu folder); the C05 done count (the 5a74744 run is in the 13 Dec log); C06's no_50 check (the other FS5 clips really are 50 fps); the Logging/Library row of the C06 mag (Down*2, not Down*4); F6's literal "…STREAM/00000.MTS"; and C14's zpool check (by-id paths are wwn-, not serials). C05 was marked non-blocking. *Fix:* fold these into the plan in odofad/database.
5. **systemd has an outdated unit loaded.** Each serve restart warns "The unit file … changed on disk. Run 'systemctl daemon-reload'". The file's mtime is 12 Dec 23:45, before this run; this run did not change it. *Fix:* run daemon-reload at a moment Wium chooses, and check the drop-ins.
6. **The Encoder side panel wraps the device line** ("GPU · default-320p-gpu ·" / "/dev/dri/renderD128"). *Fix:* cut it with … like the other side-panel lines.
7. **The zmag erase warning names drives only by sdX** ("[!] Drives sda sdc will be erased."). The guidelines pick drives by serial. *Fix:* "[!] Drives ZC20L911 (sda) and 314AKTRKFWCC (sdc) will be erased."
8. **The import logs one line.** "Import the zmags on the attached drives by magvault: zmag-02: imported" says nothing about how the safe import ran (the checks before it, the options used, the mount). *Fix:* log the safe-import steps (pool found by guid and name, labels checked, imported with the safe options, mounted at …), one INFO line each.
9. **The producer setup cuts off read-only observers.** Step 3 (db 2750, sqlite 0640) removes the runner's (llmtest's) database read. The operator added read-only ACLs for llmtest (u:llmtest:rx on db, u:llmtest:r on magvault.sqlite). *Fix:* in phase2.md, name an "observer" group, or say that other read-only users need an ACL. In the runner, record the need in serval/proposals/stage2_llmtest_rights.md.
10. **Wording (minor): "serve alive" / "serve down" in the TUI header** reads as a typo of "server" (Wium). *Fix:* "server running" / "server not running" (with "(serve)" in F1 help if the process name matters).
11. **The zmag two-pane keeps the "queued" status message after the copy is done** (minor). *Fix:* replace it with the copy's result, or clear it when the copy finishes.
12. **Logging can be marked complete with 0 of N clips logged, without a question.** *Fix:* ask "Mark complete with 0 of 4 logged?" when clips are unlogged.
13. **/etc/magvault/config-dir was missing on serval**, so a producer had no config until setup step 2 wrote it. *Fix:* the server setup in phase2.md or `magvault init --mode server` should write the pointer.

## sha256s

| File | sha256 |
|---|---|
| serval /usr/local/bin/magvault (9b5eca9) | 4f2ff7b0a99e9425d84846ef2a981c6a6e8a536f73c77bb1f0f0f5ac70e12518 |
| serval /proc/<serve pid>/exe (710160 and 736489 after the C12 restart) | 4f2ff7b0a99e9425d84846ef2a981c6a6e8a536f73c77bb1f0f0f5ac70e12518 |
| serval /usr/lib/magvault/magvault-helper (9b5eca9) | aaba7f2ab22fe3ca466cc12e3f69518287ed044f280cfb53c595140a302be63c |
| serihopper ~/mvclient-serval-bin/magvault | 4f2ff7b0a99e9425d84846ef2a981c6a6e8a536f73c77bb1f0f0f5ac70e12518 |
| before: magvault (5a74744) | ffb71dbb0f14292777352a281ea669b1e832a80d772e9c228b13d679c3c80f48 |
| before: magvault-helper (5a74744) | ab609f13e04435d0f5fa678ab1b0e1119e01cb4ead5676f9d0858e26e4a0b0ba |
| git bundle 5a74744..9b5eca9 | f1b6e7c82e3e11d0c9bf91ba20b9e328748e3a7b98e7f254d07b1322d5dc41a5 |
| runner gate on serval: serval_gate.py / cmdpolicy.py / tuipolicy.py | 3b0b35c1… / f4cb4aa2… / 64ffba83… |

## Backup

/home/magvault/backup-20261216-pre9b5eca9/ and the ZFS snapshot wildraid/magvault/db@pre-9b5eca9.

## Secret check

The report and every asset were searched for magvault's and serval's passwords with `grep -rF -f` against a 0600 file outside the repository (shredded afterwards): no match.
