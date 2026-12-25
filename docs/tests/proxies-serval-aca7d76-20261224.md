# Hardware test: the new 320p proxies on serval's card, and every proxy again (D53, D54, D58)

**Status: PASS with findings.** 36 steps: 33 PASS, 1 FAIL, 2 SKIPPED. 16 findings. The FAIL is S03.4: a clip with 5 frames missing gets 10 frames repeated and 3 dropped, not 5 repeated, and its picture ends 80 ms late. The cause is ffmpeg 8's `-fps_mode cfr` (finding 1). It does not block the run. No "Stop at once if" came up: no mag changed, no proxy was gone or broken while its new one was made, and the card never hung. The two SKIPPED steps, S05.1 and S05.5, need a cold mag. serval can't make one under this plan: an evict needs copies on two zmags, and zmag-02 is the only one that counts (finding 8).

- **Commit under test:** `aca7d76643bca72b75b5aaaf818e0fc681e2b470`, the head of `main` on 24 December 2026 ("Test plan: the new proxies on serval's card, and MagPlay told what is built"). It includes `6b1fd06` ("One command and key encode every 320p proxy again (D53)") and `5e172ef` ("Proxies follow MagPlay's proxy sheet"). **Before:** `61c51dd`.
- **Plan:** `docs/tests/plans/proxies-serval-20261224.md`.
- **Server:** serval: AMD Radeon Pro WX 2100 (polaris12), Mesa 26.2.4 radeonsi VAAPI, ffmpeg 8.0.1-3ubuntu2. **Client:** claude_vm. The tester was a Claude bot that ran and checked every step itself.
- **When:** 2026-12-24, 16:20 to 18:45 UTC. claude_vm ran out of memory at 16:34 UTC and was restarted with more RAM, which cut the first part short; see "Rules".
- **Evidence:** `docs/tests/assets/proxies-serval-aca7d76-20261224/`. `ev/` holds command output and log lines, one file per step. `cap/` holds the screens, listed in `cap/index.md`. `scripts/` holds the scripts the steps used, and `png/` the S02.4 and S03.5 pictures.
  - Path placeholders: the tester's copies of the sources and proxies are `<scratch-src>`, the tester's home `<home>`, and the copy of all proxies in S04.5 `<proxies>`.
  - Addresses: serval is `<serval>`, claude_vm `<claude_vm>`.
- **No media files are in the repository.** The only pictures are 13 small PNGs, at most 600 px wide: the S02.4 side-by-sides of test cards (equipment and cables, no person) and the S03.5 frame of a made-up clip.

## Rules

Kept:
- **No `zpool` command at all**, not even a read. No zfs command that writes. Pool state came from `magvault zmags` and `magvault zmags status`.
- **The password went only into Magvault's popups and its own hidden sudo prompt**, by `tmux paste-buffer` from the buffer `mvpw`. It never went into a file, a log, a command line, a capture or this report. Buffers were listed only with `-F '#{buffer_name} #{buffer_size}'`. No wrong password was sent.
- **Only what "Allowed" lists was done on serval:**
  - Magvault's own actions.
  - Restarts of serve: S01.1 and S01.3, the `kill -9` in S04.4 (systemd restarted serve), and S07.1.
  - The edits named in the steps, below `/srv/magvault` and `/home/magvault/config`: the two profiles, through the Profile Editor; `debug` in `magvault.conf` and back.
  - zmag-02 through Magvault only (S05.1: eject, import).
  - ffprobe and ffmpeg that read mags or proxies; every output was written on claude_vm.
  - As `mvtestask`: requests, and one `chmod` of its own inbox.
- No change to the database by hand. The catalogue was read with `sqlite3 -readonly`.
- Nothing under "Not touched" changed:
  - `/etc/ssh` was not changed: the block's sha256 is `2554d06a…` and ssh MainPID 2278, at S00 and at the end.
  - No package was installed, and the driver and network were not touched.
  - The accounts and groups are as at S00 (S07.3).
  - The snapshots were not touched.
  - The only drive touched was zmag-02's, through Magvault.
- No code changes. Nothing was committed to `main`.
- The ZFS snapshot `db@pre-<commit>` of testing-guidelines §10 was **not** taken, because no zfs write is allowed. The `sqlite3 .backup` (S00.1) stands in for it.

Slips (no harm, put right):
- **16:34 UTC, before S01:** claude_vm ran out of memory, and the kernel killed an `ffmpeg` of the tester's (about 680 MB of the VM's 2 GB; it was making the S03 clips). The VM was then restarted by the owner with 6 GiB of RAM, and `mvpw` was loaded again. The aca7d76 build on serval had finished at 16:31 UTC; it was built again from a clean start anyway (S01.1). It wiped the tester's temporary folder (the first S00 output, the clone and the copied old proxies) and ended the build's ssh. S00.2 and S00.3 were run again from 17:01, the build again from 17:03, and the evidence was kept in a folder in the tester's home from then on. The backup (S00.1) had been made at 16:20 and was read again (`ev/s00-1.txt`).
- **S03.6:** I didn't see the Confirm popup of `n` (`[ y Send to serve ]`) at first, so the HQ job waited 10 minutes for its `y`.
- **18:17, S05.3:** in the 120x36 TUI, which was already in Settings with `a` open, the keys `s a F1` opened the "Set the readers' access" password prompt and put one character in its field. Esc cancelled it ("cancelled; nothing was run"); no password was sent.
- **18:21, S05.4:** one grep wrote its output (log lines about mvtestask) to `/dev/shm/x` on serval. I deleted it at once.
- **18:31, S07.2:** my helper doesn't answer y/N questions, and `readers remove` asks one before the password. The helper timed out and closed the session before any password was given. A paste aimed at that session found no pane, so it went nowhere. The step was run again with the y/N answered at 18:34.

## Preconditions

The buffer `mvpw` (8 bytes) and the account `mvtestask` were both there at 16:20: uid 995, gid 981, `/usr/sbin/nologin`, home `/nonexistent` (missing), no group but its own. No other program had read access. 61c51dd was installed. The block `61-magvault-reader-keys.conf` was in place with ssh MainPID 2278.

## Results

| step | what | result | evidence |
|---|---|---|---|
| S00.1 | backup `/home/magvault/backup-20261224-preaca7d76/`: sqlite `.backup` (integrity ok, schema 12), both binaries, config with `encoders/`, `/etc/magvault`, the unit | PASS | ev/s00-1.txt |
| S00.2 | build 61c51dd; 37 mags, all warm; zmag-02 ONLINE, 12 copies; no readers; `status --check` ok; `encoder status --all`; file lists of mags/, proxies/, bins/ (1901 lines); sha256 of all 76 proxies; ffmpeg 8.0.1; vainfo; / 14 GB free | PASS | ev/s00-2.txt, ev/s00-2-files.txt, ev/s00-2x.txt |
| S00.3 | the old proxies of the five mags of S02 (12 files) copied to `<scratch-src>`, sha256 as on serval | PASS | ev/s00-3-old-proxies.txt, ev/s00-3-jobs.txt |
| S01.1 | build 6m44s; installed 17:10: magvault `61db5dd7…`, helper unchanged `1e400b2d…`, root 0755; the client the same binary; serve restarted; no new WARN/ERROR; health ok at 17:11 | PASS | ev/s01-build.txt, ev/s01-install.txt, ev/s01-log.txt |
| S01.2 | Profile Editor: `audio_bitrate` 128k → 48k in `default-320p-gpu` and `default-320p`, the diff only that line; "audio channels" locked; `encoder status` still GPU | PASS | ev/s01-2.txt, cap/cap-s01-2-* (findings 2, 3) |
| S01.3 | debug on: set in `magvault.conf`, because Settings says debug is "changed in the file itself, not here"; serve restarted 17:17:05 | PASS | ev/s01-3.txt, cap/cap-s01-3-settings.txt (finding 4) |
| S02.1 | the ffmpeg lines of 12 clips (FS5, FS7, FX6, A7III, VG20): GPU scale, `setsar=1`, range tv, bt709 tags, `-fps_mode cfr -r R -g R -idr_interval 0`, one mono stream per channel, `-b:a 48k`; every job "on the GPU" | PASS | ev/s02-1-lines.txt, ev/s02-log.txt |
| S02.2 | checker `--source` on all 12: 252 ok, 0 FAIL (the old proxies: 39 FAIL) | PASS | ev/s02-2-checker.txt, ev/s02-2-checker-old.txt |
| S02.3 | frame counts (`ffprobe -count_packets`): all 12 the same as the source; no gap WARN | PASS | ev/s02-3.txt |
| S02.4 | 12 side-by-sides (source, old, new; frame 0, middle, last); mean RGB within 2.1 | PASS | png/s02-4-*.png, ev/s02-4-rgb.txt (finding 5) |
| S02.5 | loudness per channel: FX6 3985 (8 mono streams) and A7III (L, R) the same as the source, in order | PASS | ev/s02-5.txt |
| S02.6 | speed and size before and after; VCE (and UVD for GPU decode) busy in every job; no amdgpu reset | PASS | ev/s02-summary.txt, ev/s02-sampler.txt, ev/s02-watch.txt |
| S03.1 | 11 made-up clips (5 s, moving picture, tone) on one card, ingested as a client into the new test project P-Proxy | PASS | ev/s03-ingest.txt |
| S03.2 | checker `--source`: 231 ok, 0 FAIL | PASS | ev/s03-2-checker.txt |
| S03.3 | full range: A03 white 235, black 16; A04 white 234, black 16; both tagged tv | PASS | ev/s03-3.txt, ev/s03-3-source.txt |
| S03.4 | 5 frames missing: 10 repeated and 3 dropped; one WARN with both counts; the picture 80 ms late at the end | **FAIL** | ev/s03-4-*.txt (finding 1) |
| S03.5 | rotation 90: upright 180x320, SAR 1:1; decoded on the CPU, encoded on the card; the next clips decoded on the card | PASS | png/s03-5-rot90.png, ev/s03-log.txt |
| S03.6 | HQ (`n`, hevc-hq) of the 1440x1080 SAR 4:3 clip: 1920x1080, SAR 1:1; `--type hq --source` all ok | PASS | ev/s03-6*.txt, cap/cap-s03-6-* (finding 7) |
| S04.1 | `U`: "37 320p job(s), 87 clip(s)", the same as `mags` and `encoder status --all`; no mag off the server (all warm); `n` queues nothing; the CLI without a terminal and `--yes` is refused, rc 1 | PASS | ev/s04-1-*.txt, cap/cap-s04-1-* |
| S04.2 | `U`, `y` at 18:09:18. Meanwhile the catalogue (89 proxies `done`) and the Library ("320p ready") still list the proxies; old proxies copied (sha256 as at S00) and played whole | PASS | ev/s04-2-*.txt, cap/cap-s04-2-run-* |
| S04.3 | a small card (VG20) committed 18:10:01; its job ran next (18:10:09), before the 35 waiting jobs | PASS | ev/s04-3-*.txt |
| S04.4 | `kill -9` of serve at 18:11:13, mid-clip; systemd restarted it at 18:11:23; "1 job(s) … queued again"; no `.partial` left, no proxy gone | PASS | ev/s04-4-kill.txt, ev/s04-watch.txt (finding 6) |
| S04.5 | 38 jobs done, none failed; checker on all 89 proxies: 1602 ok, 0 FAIL. Not checked: a cold mag keeping its old proxies (there is no cold mag) | PASS | ev/s04-5-*.txt |
| S04.6 | 16 min 53 s for 89 clips (485.6 s of footage); the same 76 proxies 33,253,543 → 30,344,070 B; the snapshots hold 1.6 GB, proxies 3.8 MB → 34.4 MB | PASS | ev/s04-6-*.txt, cap/cap-s04-6-f-* |
| S05.1 | evict of a mag with one zmag copy: refused, "evicting needs two". Done: eject of zmag-02, no WARN `zmags not read` after it; import, ONLINE | SKIPPED | ev/s05-1-*.txt (finding 8) |
| S05.2 | a 40-character export name: `magvault exports` keeps a 4-space gap. Not checked: `u` and the Dashboard's cold-pull rows (no cold pull) | PASS | ev/s05-2.txt |
| S05.3 | mvtestask with read access and the right to ask; F1 says "(any one of them)"; `chmod 0750`: one WARN, "press s to mend it", health `problem`; `s` and the password: one INFO, 2770, health ok | PASS | ev/s05-3-*.txt, cap/cap-s05-3-* (findings 9, 10) |
| S05.4 | 60 requests for a missing mag: 60 answers, 20 WARN, the "not logged" line, and after a minute "40 more refusal(s) in that minute were not logged" | PASS | ev/s05-4.txt |
| S05.5 | `u` after the last request is gone: needs a cold pull | SKIPPED | (finding 8) |
| S05.6 | `reader-keys.md` and `read-access.md` against the last test's findings 1–6: all six done | PASS | ev/s05-6-sop.txt (finding 12) |
| S06 | screens at 120x36 and 150x42: the Encoder screen (key line 115 characters, with `U`), its F1, the `U` question, the running queue, the Profile Editor on `default-320p` | PASS | cap/cap-s06-*, cap/cap-s04-2-run-* (findings 11, 13) |
| S07.1 | `debug: no` again, `magvault.conf` the same as the backup; serve restarted 18:31:20. P-Proxy, its two mags and the export stay | PASS | ev/s07-1.txt |
| S07.2 | `readers remove mvtestask`; no program has read access; zmag-02 ONLINE; 39 mags warm; health ok | PASS | ev/s07-2.txt |
| S07.3 | as S00.2; `reconcile --all --verify-hashes`: 39 ok; mags/: only the two new mags added, no file of another mag changed | PASS | ev/s07-3*.txt |
| S07.4 | the scratch folder and the card's loop device deleted; the password buffer deleted and its tmux server killed after the push | PASS | (below) |
| S07.5 | this report; the search for the password and secrets | PASS | (below) |

## S02: the card's ffmpeg line, in full

The five mags are FS5 Mag06 (`1a698ccd`), FS7 Mag07 (`9a129a62`), FX6 Mag03 (`668d0a2e`), A7III Mag04 (`a25b4c7b`) and VG20 Mag05 (`0a7e3094`). Their 320p jobs were requeued at 17:18:14 and were all done by 17:22:32. Each job's log line says "done: N clip(s) on the GPU (default-320p-gpu)". No clip used the CPU profile.

Every line `serve` ran, taken from the DEBUG log, is in `ev/s02-1-lines.txt` (15 lines, 12 clips). Three of them follow, whole: one decoded on the card, one decoded on the CPU, and one interlaced.

FS5 `Clip0001.MXF` (H.264, decoded on the card):
```
ffmpeg -hide_banner -nostdin -y -loglevel error -hwaccel vaapi -hwaccel_device /dev/dri/renderD128 -hwaccel_output_format vaapi
 -i 20150101_Ngorongoro-Crater_FS5_video_1a698ccd-…/PRIVATE/XDROOT/Clip/Clip0001.MXF
 -map 0:v:0 -map 0:a:0 -map 0:a:1 -map 0:a:2 -map 0:a:3 -map_metadata 0 -map_chapters -1 -timecode 00:00:00:00
 -vf scale_vaapi=w=568:h=320:format=nv12,setsar=1,setparams=range=tv:color_primaries=bt709:color_trc=bt709:colorspace=bt709
 -fps_mode cfr -r 25/1 -c:v h264_vaapi -rc_mode CQP -qp 26 -g 25 -idr_interval 0
 -color_range tv -color_primaries bt709 -color_trc bt709 -colorspace bt709 -c:a aac -b:a 48k -movflags +faststart -f mp4 -progress pipe:1 -nostats .Clip0001.MXF.mp4.partial
```

FX6 `PDTV-FX6_3985.MXF` (H.264 High 4:2:2 Intra, full range, 8 channels). The card cannot decode it. The first try fails (ffmpeg exit 218, logged as INFO "the GPU cannot decode h264 High 4:2:2 Intra"), and the clip is then decoded on the CPU and scaled and encoded on the card:
```
ffmpeg -hide_banner -nostdin -y -loglevel error -vaapi_device /dev/dri/renderD128
 -i 20261127_Serengeti_FX6_video_668d0a2e-…/XDROOT/Clip/PDTV-FX6_3985.MXF
 -map 0:v:0 -map 0:a:0 -map 0:a:1 -map 0:a:2 -map 0:a:3 -map 0:a:4 -map 0:a:5 -map 0:a:6 -map 0:a:7 -map_metadata 0 -map_chapters -1 -timecode 05:35:47:38
 -vf scale=out_range=tv,format=nv12,hwupload,scale_vaapi=w=568:h=320:format=nv12,setsar=1,setparams=range=tv:color_primaries=bt709:color_trc=bt709:colorspace=bt709
 -fps_mode cfr -r 50/1 -c:v h264_vaapi -rc_mode CQP -qp 26 -g 50 -idr_interval 0
 -color_range tv -color_primaries bt709 -color_trc bt709 -colorspace bt709 -c:a aac -b:a 48k -movflags +faststart -f mp4 -progress pipe:1 -nostats .PDTV-FX6_3985.MXF.mp4.partial
```

VG20 `M2U00001.MPG` (MPEG-2, interlaced, stereo; decoded and deinterlaced on the card):
```
ffmpeg -hide_banner -nostdin -y -loglevel error -hwaccel vaapi -hwaccel_device /dev/dri/renderD128 -hwaccel_output_format vaapi
 -i 20110501_Maasai-Mara_VG20_video_0a7e3094-…/MP_ROOT/100PNV01/M2U00001.MPG
 -map 0:v:0 -filter_complex [0:a:0]asplit=2[s0c0][s0c1];[s0c0]pan=mono|c0=c0[a0c0];[s0c1]pan=mono|c0=c1[a0c1] -map [a0c0] -map [a0c1]
 -map_metadata 0 -map_chapters -1 -metadata timecode= -metadata:s:v:0 timecode=
 -vf deinterlace_vaapi=mode=bob:rate=frame,scale_vaapi=w=568:h=320:format=nv12,setsar=1,setparams=range=tv:color_primaries=bt709:color_trc=bt709:colorspace=bt709
 -fps_mode cfr -r 25/1 -c:v h264_vaapi -rc_mode CQP -qp 26 -g 25 -idr_interval 0
 -color_range tv -color_primaries bt709 -color_trc bt709 -colorspace bt709 -c:a aac -b:a 48k -movflags +faststart -f mp4 -progress pipe:1 -nostats .M2U00001.MPG.mp4.partial
```

What differs from clip to clip, from `ev/s02-1-lines.txt`:
- **Full-range sources** (FX6 3986 and A7III C0001, both decoded on the card) get `scale_vaapi=…:out_range=tv`. On the CPU route the same is done by `scale=out_range=tv` before `hwupload`.
- **Rates:** `-r` and `-g` follow the source: 25 for FS5 00000.MTS, Clip0001 and both interlaced 25i clips, and 50 for the rest. `-idr_interval 0` is always there.
- **Sound:** stereo sources (A7III, VG20, FS5 MTS) get `asplit` and one `pan=mono` per channel. MXF sources map their mono streams one by one: 4 on FS5 and on FX6 3986 and FS7 A019C002, 8 on FX6 3985 and FS7 A019C001/C003.
- **Decoded on the CPU** (4:2:2 only): FS5 Clip0002 and Clip0003 (H.264 High 4:2:2), FX6 3985 (High 4:2:2 Intra), FS7 A019C001 (High 4:2:2) and FS7 A019C003 (MPEG-2 4:2:2, interlaced). A019C003's line has `bwdif=mode=send_frame` before `scale=out_range=tv`. FS7 A019C001 went straight to the CPU, because serve had already learned that format in the same job run. Every other new 4:2:2 format had one failed GPU try first (finding 6).
- **Timecode:** each MXF line carries the source's start timecode (`-timecode …`). Sources with none get `-metadata timecode=` instead.

The rest of S02:
- **S02.2.** The checker with `--source` gives 12 files, 252 ok and 0 FAIL. The old proxies give 213 ok and 39 FAIL: V3 12, V6 12, V9 7, A1 4, V1 3, S3 1.
- **S02.3.** All 12 have the same frame count as the source. FS5 00000.MTS is coded as fields: 260 packets make 130 frames, and the proxy has 130. There was no WARN of any kind in the window.
- **S02.4.** The side-by-sides are in `png/`. The mean RGB of each tile is within 2.1 of the source.
  - The full-range sources (A7III, FX6) are 1.7 to 2.1 levels darker at about 40/255 on the new proxy, while the old proxy was within 0.3 (finding 5).
  - `select=eq(n,0)` gave no frame for the FS5 MTS source, so that tile uses the source's first decoded frame.
- **S02.5.** FX6 3985 has 8 mono streams, in the same order and at the same loudness as the source; the 5 silent ones are at -91 dB in both. On the A7III, L and R become a:0 and a:1, at the same loudness.
- **S02.6.**
  - Encode time against the 21 December run: FS5 63 → 61 s, FX6 84 → 88 s, FS7 84 → 101 s, A7III 4 → 2 s, VG20 6 → 5 s.
  - Size of the proxies: FS5 736,218 → 389,259 B, FS7 792,314 → 482,377, FX6 733,660 → 411,247, A7III 84,910 → 72,378, VG20 280,730 → 267,970.
  - The engines (amdgpu_pm_info and the amdgpu_fence_info counters, read every 2 s): VCE was powered up and its fence counter rose in every job. UVD did the same for clips decoded on the card. The load went up to 8.2 during CPU decoding. No amdgpu reset or ring timeout.

## S03.3: full range, in full

The sources: A03 is 8-bit `yuvj420p`, `color_range=pc`, white Y 255 and black 0. A04 is 10-bit HEVC `yuv420p10le`, `pc`, white 1022 of 1023 and black 0 (`ev/s03-3-source.txt`, signalstats on frame 0).

Both were decoded on the card with the full-range line:
```
-hwaccel vaapi … -i …/CLIPS/A03_fullrange_8bit.mp4 -map 0:v:0 -map 0:a:0 …
 -vf scale_vaapi=w=568:h=320:format=nv12:out_range=tv,setsar=1,setparams=range=tv:color_primaries=bt709:color_trc=bt709:colorspace=bt709
 -fps_mode cfr -r 25/1 -c:v h264_vaapi -rc_mode CQP -qp 26 -g 25 -idr_interval 0 -color_range tv … -b:a 48k …
```
A04's line is the same.

The proxies, measured at frames 0, 62 and 124 over the white and black areas (`ev/s03-3.txt`):

| proxy | white Y (min/max/mean) | black Y (min/max/mean) | tags |
|---|---|---|---|
| A03 (8-bit pc) | 235 / 235 / 235.0 at all three frames | 16 / 16 / 16.0 at all three | yuv420p, `color_range=tv`, bt709 ×3 |
| A04 (10-bit pc HEVC) | 234 / 234 / 234.0 at all three frames | 16 / 16 / 16.0 at all three | yuv420p, `color_range=tv`, bt709 ×3 |

Both are within 2 of 235 and 16, and both are tagged tv. Neither failed.

## S03.4 (FAIL)

A06 has 120 frames at 25 fps with 5 frames missing after frame 59, so the time jumps by 0.24 s there. The proxy has 127 frames and lasts 5.08 s. The WARN is: "CLIPS/A06_5missing.mp4 has gaps or an uneven frame rate: 10 frame(s) repeated and 3 left out, so that picture and sound stay in step (127 frames, the source has 120)".

Matching each proxy frame to its source frame (`ev/s03-4-match.txt`, by the clock in the top-left corner) shows:
- frame 59 repeated 5 times, as it should be;
- 5 more repeats after that (proxy frames 65 and 69 to 73);
- source frames 64 to 66 left out;
- the picture 80 ms behind its own time to the end of the clip.

The same source through ffmpeg 8.0.1 on claude_vm's CPU, with no card, gives `frame=127 dup=10 drop=3` with `-fps_mode cfr -r 25/1`, with or without the sound. With `-vf fps=25` it gives 125 frames, frame 59 repeated 5 times and nothing else, in step to the end (`ev/s03-4-cpu-control.txt`, `ev/s03-4-fpsfilter-control.txt`).

So the extra repeats come from the cfr muxer logic, not from the card.

The uneven clip A08 (.mov, timescale 600) got a WARN of "21 repeated and 21 left out (151 frames, the source has 151)" and passes the checker.

## The screen review (§11)

Seen at both sizes, 150x42 and 120x36:
- **The Encoder screen:** idle, with `U`'s question; running; F1; and the question asked during a run. During a run the question says "37 320p job(s), 86 clip(s)?" and "1 job(s) running now go on; re-queue them when they have ended". The key line is 115 characters with `U` and fits at 120.
- **The Profile Editor:** on both 320p profiles, and the save and leave paths (S01.2).
- **Settings, `a`:** the popup, the right-to-ask prompt and its answer, the closed-inbox warning, "cancelled; nothing was run", and F1.
- **The Dashboard:** with the snapshots popup (`f`).

Clear of the border and wrapped where long: the closed-inbox warning ("… press s / to mend it"), the right-to-ask answer (three lines), the `U` question at both sizes, and every key line.

Not right:
- the Profile Editor's message on the locked row is cut at 150x42 (finding 3);
- one line of the Encoder's F1 touches the border (finding 11).

## Findings

1. **A gap of 5 missing frames gives 10 repeated and 3 dropped frames, and the picture ends 80 ms late (S03.4, FAIL).** `-fps_mode cfr -r R` in ffmpeg 8.0.1 does this, with or without sound and with or without the card. The Encoder's F1 says "A frame is repeated only where the source has a gap", which is not so here. *Fix:* put the rate in the filter graph (`fps=R` before `scale_vaapi`, or before `hwupload` on the CPU route) and drop `-fps_mode cfr`. In the same control, that repeats exactly the 5 missing frames and keeps picture and sound in step. Check A08 (uneven) again with it.
2. **The Profile Editor still says "unsaved changes" after Ctrl+S has saved (S01.2).** After both saves the header kept "unsaved changes". A second Ctrl+S gave "refused: nothing to save: no value changed". Down in the file list no longer moved and `r` did nothing. Esc asked "Discard changes and leave the Profile Editor? The edited values are not saved", although they were saved (the file had 48k). *Fix:* clear the edit state after a save, as after `r`.
3. **The message on a locked row is cut at 150x42 (S01.2).** Enter on "audio channels" shows "audio channels is always the source's, enforced at e…". *Fix:* wrap it, as the other popups do.
4. **Settings can't switch debug on (S01.3).** The plan expected it. Settings says the non-path settings, debug among them, are "changed in the file itself, not here", so the tester edited `magvault.conf` and restarted serve. *Fix:* the plan should name the file. Or Settings could offer debug, which is the one a tester needs.
5. **Full-range sources come out about 2 levels darker in the dark tones (S02.4).** The A7III and FX6 tiles are 1.7 to 2.1 darker at about 40/255 than the source; the old proxies were within 0.3. It is within the plan's tolerance, and black and white are exact (S03.3). *Fix:* none needed. If it matters to MagPlay, compare `scale_vaapi out_range=tv` with a CPU `scale=out_range=tv` on the same frame.
6. **The card tries every new 4:2:2 format once, and again after each restart of serve (S02.1, S04.4).** It is one failed try of 1 to 2 s per format, logged as INFO. After the `kill -9`, FX6 3985 was tried on the card again, which shows the learning is kept only in memory. *Fix:* keep what was learned across restarts, or read the profile and chroma with ffprobe before the first try.
7. **An ad-hoc job is refused for a mag of a temp project (S03.6).** This is by design, but the plan's S03 makes a temp project and then asks for `n` on it. It was done by approving P-Proxy first (`projects approve P-Proxy`). *Fix:* say so in the plan, or let `n` say "approve the project first" in its refusal.
8. **An evict needs copies on two zmags, and the plan expects one to be enough.** S05.1 says "a mag with copies on two zmags is not needed again. With one on zmag-02, evicted, …". `zmags evict` at aca7d76 still refuses with "has 1 zmag copy(ies); evicting needs two" (`src/zmag/apply.rs`, `two_copies`). Of serval's zmags only zmag-02 counts; zmag-03 to 05 are forgotten. With no cold mag, S05.1, S05.5, the cold part of S04.5 and the `u` part of S05.2 could not be run. *Fix:* either the plan allows a loop zmag for the second copy (as the sshd test did), or, if one copy was meant to be enough, the code and `zmags --help` change.
9. **The inbox warnings are logged under `zmag`, not `readers` (S05.3, S05.4).** That covers "mvtestask closed its folder in the inbox…", "serve can read the requests of mvtestask again" and the request refusals. *Fix:* log them under `readers`, where `readers add`, `remove` and `setup` are.
10. **After `s` mends a closed inbox, the popup does not say so (S05.3).** It shows only "1984 folder(s) and file(s) of the archive looked at, 0 ACL entry(ies) set". The log has the INFO "serve can read the requests of mvtestask again", but the popup doesn't. *Fix:* add "the inbox of mvtestask is open to serve again" to the answer.
11. **One line of the Encoder's F1 touches the right border.** "…a GPU failure is redone on CPU (WARN). Every key is a request to serve.║" has no space before the border, at both sizes. *Fix:* wrap one column earlier.
12. **`reader-keys.md` does not say that `folders` shows `pulls: yes` (S05.6).** Everything else of the last test's findings 1 to 6 is there. *Fix:* one line under "Ask for a cold mag".
13. **On `default-320p`, the Profile Editor's check says "the 320p profile (magvault.conf, or its default): every new mag's proxies use it".** The proxies use `default-320p-gpu` while the card works, as the Encoder screen says. *Fix:* "used when the card is not there (CPU)", or show the warning on the profile serve uses.
14. **The proxies' snapshots hold the old proxies (S04.6).** After a full requeue, the proxies' snapshots went from 3.8 MB to 34.4 MB; "can be freed" says 3.6 MB, because the older snapshots (golden, before-destructive) hold the same blocks. This is expected, not a defect. *Fix:* none; MagPlay's admins should know that `U` costs about one more copy of proxies/ until the snapshots age out.
15. **`readers remove` asks y/N before the password and has no `--yes` (S07.2).** That is fine at a terminal. A script that answers only the password hangs. *Fix:* `--yes`, as `encoder requeue --all-320p` has.
16. **claude_vm ran out of memory at 16:34 UTC** (an `ffmpeg` of the tester's, about 680 MB on a 2 GB VM) and was restarted with 6 GiB. That cost the first S00 output and the first build. Not Magvault's. After the restart the tester ran one ffmpeg at a time on claude_vm. *Fix (testing-guidelines §10):* keep the evidence in a durable folder from the start, never in `/tmp`, and run heavy ffmpeg work on serval where the plan allows it.

## sha256

| file | sha256 |
|---|---|
| `/usr/local/bin/magvault` (aca7d76, installed 17:10) | `61db5dd786a6d3b1e15b71c1eab67dad15e2432e44bb45f2fc4a017b909ec5f7` |
| `/usr/lib/magvault/magvault-helper` (unchanged) | `1e400b2d0500dba068335165ac0c67a4a35bc1e05926dd87a6ff764b47c6382e` |
| the old `/usr/local/bin/magvault` (61c51dd, in the backup) | `e27f20f22bb8b8bc11e591b9e90811db40b0ee96d8d8d7acf16318f9a5087e16` |
| the backup's `magvault.sqlite` | `fe66b7d84cedd7cf34f3cfabf950db129407511b89f312f17e5c5c9fb5ab1d5d` |
| `/etc/ssh/sshd_config.d/61-magvault-reader-keys.conf` (at S00 and the end) | `2554d06af9db3316f98c962dac475cdc8c10b378e22ce825d8bd618bc36e3312` |

The sha256 of every proxy before is in `ev/s00-2x.txt`, and after in `ev/s07-3x.txt` and `ev/s04-6-sha-after.txt`. All 76 old proxies changed and 13 are new (S03, S04.3).

## The end state

**Backup:** `/home/magvault/backup-20261224-preaca7d76/`, with the sqlite `.backup`, both old binaries, the config with `encoders/` (the 128k profiles), `/etc/magvault` and the unit. `magvault.conf.before-debug` was added at 17:17.

**Left on serval:**
- aca7d76 installed.
- `audio_bitrate: 48k` in `default-320p.enc` and `default-320p-gpu.enc`, as the plan asks.
- `debug: no`.
- The project P-Proxy (approved at 17:47) with Mag01 (the 11 made-up clips, `b75c5d75`) and Mag02 (the VG20 card of S04.3, `e680eb92`).
- The custom output `custom_encode/<Mag01>/hevc-hq/`.
- The export `S05-2-Proxy-export-name-of-forty-chars-x`.
- All 89 proxies new.
- zmag-02 ONLINE with 12 copies; 39 mags warm.
- `mvtestask` with no read access, as at S00; the account is the owner's to remove.
- The client's staging on claude_vm keeps copies of four mags "until a second backup exists", as Magvault does.

**Deleted on claude_vm:** the scratch folder with the source copies, the made-up card and the proxy copies; the card's loop device; the password buffer and its tmux server.

**The search:** this report and every file under the assets folder were searched for the password (from the buffer, before it was deleted): no match. They were also searched for private-key headers and public key bodies, the WireGuard addresses, the tester's home path and the 2 names in the archive's people list: no match. Only the placeholders are left.
