# Phase 2 Slice 4 (Encoder): hardware test on elever's AMD GPU, commit 5d6f535

- **Date:** 2026-12-03, about 00:30–01:00 SAST (2026-12-02 22:30–23:00 UTC; log times below are UTC).
- **Server:** elever. **Client:** rafiki, with the producer key.
- **No code was changed.** `/home/magvault/magvault` was fast-forwarded as `magvault` from 6bf6b2f to **5d6f535** ("Phase 2 Slice 4: Encoder"), built in release mode and installed.

## Summary

| Step | Result |
|---|---|
| Prep: `render` group, `vainfo` as magvault, render device | **PASS**. magvault was *not* in `render`; it was added |
| 1. Real GPU encode (h264_vaapi), queued jobs and Phase 1 e2e | **PASS**. No fallback WARN; GPU busy reached 100 % |
| 2a. GPU → CPU, device missing at serve start | **PASS**. One WARN; valid CPU proxy |
| 2b. GPU → CPU, VAAPI failure during a job | **PASS**. WARN plus rerun on CPU; valid proxy (see the finding on restart) |
| 2c. Config restored, VAAPI back | **PASS** |
| 3. Encoder TUI `t`: pause, resume, priority, cancel a running job, ad-hoc job | **PASS**, with one TUI bug (selection jumps after a priority re-sort) |
| 3. CLI equivalents and refusals | **PASS** |
| 4. Producer refusal | **PASS** as the producer account; **logging gap** for the rafiki routes |
| `cargo test` / Phase 1 e2e as root | **PASS**: 102 unit tests; `ALL PHASE 1 E2E CHECKS PASSED`, 128 ok in 11m13s |

## Setup (step 0)

- **Backup:**
  - `/home/magvault/backup-20261203-pre5d6f535/` holds the old binaries (6bf6b2f), `config/` (`magvault.conf`, `path.conf`), `/etc/magvault`, `encoders/`, the sqlite DB and `id magvault` from before the test.
  - ZFS snapshot `wildraid/magvault/db@pre-5d6f535`.
- **Build:**
  - `cargo build --release` gave one warning: `field name is never read` (`src/profiles.rs:33`).
  - Installed `/usr/local/bin/magvault` has sha256 `39d221691c82cba12c2f88ffa1594a6e6d289be8ad9c45c9e2cbdfa836a571c8`.
  - `magvault-helper` is unchanged, `84ddbcf35abd21486260078f174e4496740a85cf0825f3ca4c9046f21e6b4ae6`.
- **rafiki binaries:**
  - Copied host to host from elever. The sha256 sums match on both hosts.
  - The old pair is in `~/mvclient-bin/old-20261203-pre5d6f535/`.
- **`magvault init` re-run** (the doc's "run init again" step):
  - Without `--config` it stops with `error: init needs --config <dir>`.
  - With `--config /home/magvault/config` it created `/srv/magvault/encoders/default-320p-gpu.enc`. The existing `default-320p.enc` and `hevc-hq.enc` were kept.

## Prep: the AMD GPU path

| Item | Value |
|---|---|
| GPU | `06:00.0 VGA … AMD/ATI Lexa XT [Radeon PRO WX 2100] [1002:6995]` (Polaris 12). The BMC has a Matrox G200eW at `08:03.0` |
| Render device | `/dev/dri/renderD128` (`crw-rw---- root render 226,128`, by-path `pci-0000:06:00.0-render`). `card1` is the AMD, `card0` the Matrox |
| Kernel | 7.0.0-44-generic |
| VA driver | `Mesa Gallium driver 26.0.8-1ubuntu0.3 for AMD Radeon Pro WX 2100 (radeonsi, polaris12, ACO, DRM 3.64, …)` |
| VA-API | 1.23 (libva 2.22.0) |
| Encode entrypoints (`VAEntrypointEncSlice`) | H264ConstrainedBaseline, H264Main, H264High, HEVCMain |
| Decode only (VLD) | HEVCMain10, MPEG2, VC1, JPEG. Plus `VAProfileNone: VideoProc` |
| ffmpeg used by serve | `/usr/bin/ffmpeg` 8.0.1-3ubuntu2 |

- **render group:**
  - Before: `groups=108(magvault),1001(magvault-spool),1002(magvault-producer)`. magvault was **not** in `render`.
  - `usermod -aG render magvault` was run, then serve was restarted.
  - After: `…,991(render),…`. **The membership is kept.**
- **vainfo:**
  - `sudo -u magvault vainfo --display drm --device /dev/dri/renderD128` lists `VAEntrypointEncSlice` for H264, as the doc requires.
- **Packages:**
  - `vainfo` was not installed. `apt install vainfo radeontop` also pulled in `libva-wayland2` and `libxcb-dri2-0`.
  - The doc-style `mesa-va-drivers` has **no install candidate on Ubuntu 26.04.1**. `radeonsi_drv_video.so` already comes from `mesa-libgallium`, so nothing else was needed.

## 1. Real GPU encode: PASS

Seven 320p jobs ran on test-project mags only: RealTest ×2, S2TuiApproved, S2TuiReal, S2CliApproved2, S2CliRenamed and S2RetestApproved. Every one ran on the GPU. Example log lines:

```
2026-12-02T22:35:08Z  INFO   encoder   320p job 0d945cb4 for 20261127_ad404700-… started: 3 clip(s), GPU profile default-320p-gpu
2026-12-02T22:35:17Z  INFO   encoder   320p job 0d945cb4 for 20261127_ad404700-… done: 3 clip(s) on the GPU (default-320p-gpu) in 9 s
2026-12-02T22:43:39Z  INFO   encoder   320p job 16fd697e for 20150101_05aaef20-… started: 4 clip(s), GPU profile default-320p-gpu
2026-12-02T22:43:53Z  INFO   encoder   320p job 16fd697e for 20150101_05aaef20-… done: 4 clip(s) on the GPU (default-320p-gpu) in 13 s
```

- **ffmpeg command line** (from `ps`):

  ```
  -vaapi_device /dev/dri/renderD128 … -vf format=nv12,hwupload,scale_vaapi=w=568:h=320 -c:v h264_vaapi -rc_mode CQP -qp 26 -c:a aac -b:a 128k -movflags +faststart -f mp4
  ```

- **No "falling back" WARN** on any clean run (count 0).
- **Proof of GPU use:**
  - `/sys/class/drm/card1/device/gpu_busy_percent` was sampled each second for about 15 min. It was **100 %** while jobs ran (first at 22:35:13Z) and 0 when idle.
  - 44 of 1499 samples were above 0.
- **Proxies** landed in `proxies/db/<mag>/<rel>.mp4`. DB `proxy_status`: 15 ready, 1 none (a non-clip). ffprobe results:
  - `C0002.MP4.mp4`: h264 568x320 yuv420p, 50/1, **288 frames** (source 1920x1080 50 fps, 288 frames); aac 2 ch.
  - `00000.MTS.mp4` (AVCHD): 25 fps, 143 frames, aac **6 ch** (no downmix, as the rules say).
- **Phase 1 e2e** (`tests/e2e-phase1.sh` as root, fresh clone at 5d6f535): `ALL PHASE 1 E2E CHECKS PASSED`, **128 ok**, 0 FAIL, real 11m13s.
  - The Encoder section took the GPU branch (`encoder status: backend (GPU)`).
  - The doc's "129 checks" is the CPU count. The extra check `GPU not usable at start: CPU profile, one WARN` only runs when the device is unusable. So 128 is the expected count on a usable GPU.
  - Loop devices were the same before and after, and nothing was left mounted under `/media`.
- **`cargo test`:** 102 passed.

## 2. GPU → CPU fallback: PASS

The device was broken through `vaapi_device` in `/home/magvault/config/magvault.conf`. No `/dev/dri` node was moved.

**2a. Missing device** (`vaapi_device: /dev/dri/none`, serve restarted):

```
2026-12-02T22:36:58Z  WARN   encoder   GPU not used, 320p jobs run on the CPU profile default-320p: /dev/dri/none: No such file or directory (os error 2) (is magvault in group render? check with vainfo)
… 320p job 44b46320 … done: 1 clip(s) on the CPU (default-320p) in 2 s
```

The proxy is valid: h264 568x320, 50/1, 192 frames; aac 2 ch.

**2b. VAAPI failure during a job** (`vaapi_device: /dev/null`, which passes the start check and makes ffmpeg fail):

```
2026-12-02T22:38:01Z  INFO   encoder   encoder: GPU (default-320p-gpu on /dev/null)
2026-12-02T22:38:06Z  INFO   encoder   320p job 028523b2 for 20261127_ea289188-… started: 1 clip(s), GPU profile default-320p-gpu
2026-12-02T22:38:07Z  WARN   encoder   320p job 028523b2 for 20261127_ea289188-…: GPU encode failed (ffmpeg exit 187: Device creation failed: -542398533.); rerunning the job on the CPU profile default-320p
2026-12-02T22:38:09Z  INFO   encoder   320p job 028523b2 for 20261127_ea289188-… done: 1 clip(s) on the CPU (default-320p) in 2 s
```

- The proxy is valid: h264 568x320, 50/1, 192 frames; aac 2 ch. No `.partial` file was left.
- The DB shows the job as `done`.

**2c. Restore:**

- The original `magvault.conf` was copied back. `cmp` against the pre-test backup is identical, mode and owner are unchanged (`-rw-r--r-- magvault:magvault-producer`), and `producer_keys: rafiki` is kept.
- After a serve restart: `encoder: GPU (default-320p-gpu on /dev/dri/renderD128)`.
- A requeued job logged `done: 1 clip(s) on the GPU (default-320p-gpu) in 2 s`.

**Findings:**

- **Backend changes need a serve restart, but `encoder status` doesn't show that.**
  - With `/dev/dri/none` the worker chose CPU at start. I then edited the config to `/dev/null` without a restart.
  - `encoder status` printed `encoder  GPU · default-320p-gpu · /dev/null`, but the next job still ran `CPU profile default-320p` with no WARN.
  - Cause: the status line is worked out from the config *by the caller* at call time, not taken from serve's live backend.
  - The same thing shows for the producer (step 4): as `magvault-producer`, `encoder status` prints `CPU · default-320p (GPU not usable: /dev/dri/renderD128: Permission denied (os error 13) …)` while serve is encoding on the GPU.
- **Log order:** the start INFO says "see the next line" for the reason, but a `job-requeue` INFO came in between it and the WARN.
- **Pixel format:** some proxies are `yuvj420p` and others `yuv420p` on both backends. It follows the source's full or limited range. This is not a bug.
- **Unreadable exit code:** `ffmpeg exit 187: Device creation failed: -542398533.` is accurate but hard to read for an admin. A hint like "check vaapi_device" would help.

## 3. Encoder TUI / CLI: PASS (one TUI bug)

The TUI was driven by a pty bot as `magvault` (`magvault --config /home/magvault/config ui`). The header reads `MAGVAULT · server · Encoder · magvault · admin`.

| Action | TUI result | Server log |
|---|---|---|
| `p` pause | header `Queue · PAUSED`; status line `encoder queue paused (a running job finishes; no new job starts)` | `22:39:55Z INFO encoder encoder-pause by magvault: …` |
| `+` priority | job shows `prio +1` / `+2` | `22:40:28Z INFO encoder job-priority by magvault: 320p job 1986c906 …: priority 1` |
| `n` ad-hoc, step 1 (mag) | lists the mags | |
| `n` ad-hoc, step 2 (files) | `[x] whole mag` plus per-clip toggles | |
| `n` ad-hoc, step 3 (profile) | `default-320p-gpu (h264_vaapi · 320p · qp 26)`, `default-320p (libx264 · crf 23)`, `hevc-hq (libx265 · source size · 40Mb/s)` | |
| `n` ad-hoc, Confirm then `y` | | `22:43:00Z INFO encoder job-new by magvault: custom job b99f941a … queued: 1 clip(s), profile default-320p-gpu, to custom_encode/20261127_ea289188-…/default-320p-gpu/ (not a proxy)` |
| Second ad-hoc (hevc-hq, 4 clips) | | `22:43:14Z … job-new … custom job 1c7cb8bf …` |
| `p` resume | `Queue · running`; jobs ran in priority order (+2, +1, then the two +0 jobs, oldest first) | `22:43:36Z INFO encoder encoder-resume by magvault` |
| `c` cancel the running job, then `y` | Active row showed a progress bar (10 %, 0/4 clips); confirm read `Cancel custom job 1c7cb8bf …? A running clip stops; clips already done stay.` | `22:44:29Z … job-cancel by magvault: … cancel requested (the running clip stops)` and `22:44:30Z … cancelled (0 of 4 clip(s) done)`; ffmpeg gone, no partial file |

- **Ad-hoc output:** `custom_encode/20261127_ea289188-…/default-320p-gpu/PRIVATE/M4ROOT/CLIP/C0001.MP4.mp4`.
  - It was encoded on the GPU in 2 s: h264 568x320, 50/1, 192 frames; aac 2 ch.
  - It is not linked as a proxy.

**CLI equivalents** (as magvault; all logged as `… by magvault`):

| Command | Result |
|---|---|
| `encoder pause` | rc 0 |
| `encoder new <mag> --profile hevc-hq --file PRIVATE/AVCHD/BDMV/STREAM/00000.MTS` | job e65c5405 queued |
| `encoder priority e65c5405 5` | rc 0 |
| `encoder priority e65c5405 10` | `error: refused by serve: priority 10 must be between -9 and 9 (0 is normal)` (rc 1, logged WARN) |
| `encoder resume` | job started on `CPU profile hevc-hq` |
| `encoder cancel e65c5405` | while running: `cancelled (0 of 1 clip(s) done)` within 1 s |
| `encoder new <mag> --profile default-320p` | done on the CPU in 2 s, to `custom_encode/<mag>/default-320p/…C0001.MP4.mp4` (h264 568x320, 192 frames) |
| `encoder new … --profile nosuch` | refused `no valid encoder profile "nosuch"` |
| `encoder new … --file no/such.MP4` | refused `no/such.MP4 is not a clip of mag …` |
| `encoder requeue` | used for steps 1 and 2 |

**Findings (TUI):**

- **Bug: the selection follows the row, not the job, after a priority re-sort.**
  - With 1986c906 selected on row 2, the first `+` raised it to +1, and the list re-sorted it to row 1.
  - The cursor stayed on row 2, so the second `+` changed **16fd697e**, a different job. The log shows the two different jobs.
  - This was reproduced a second time: after `+`, the "Selected job" panel had switched to 16fd697e.
  - Pressing `+` twice in a row changes two different jobs.
- **The first ad-hoc Confirm hides its button.** For a 320p-gpu job the long `Destination (fixed): custom_encode/<uuid mag>/default-320p-gpu/` wraps onto two lines. The `[ y  Send to serve ]` line is then pushed out of the box. `y` still works. The hevc-hq confirm (shorter path) shows the button.
- **The ad-hoc mag list includes a temp-project mag** (`RetestTemp (T)`). This was not tested further; it is mentioned in case ad-hoc jobs on temp mags should not be offered.
- **Cancelling an ad-hoc job leaves its empty folders** under `custom_encode/<mag>/hevc-hq/PRIVATE/AVCHD/BDMV/STREAM/`. The temp file itself is removed.
- **Finished rows name the base profile:** they show the job profile (`default-320p`) even when the job ran on `default-320p-gpu`. Only the log says which backend ran it.

## 4. Producer refusal: PASS (logging gap on rafiki)

**From rafiki** (producer key; `role.cache` = `producer`):

```
$ ~/magvault.sh encoder pause            (also: encoder status, encoder cancel 16fd697e)
error: `encoder` is a server command; this config directory is a client (`mode: client`)   [rc=1]
$ ssh -i ~/.ssh/magvault_dit-rafiki magvaultclient@elever "encoder pause"
error: command refused by the Magvault gate                                                 [rc=1]
$ ssh -i ~/.ssh/magvault_dit-rafiki magvaultclient@elever "magvault encoder pause"
error: command refused by the Magvault gate                                                 [rc=1]
```

- The queue was not changed (`queue running`).
- **Logging gap:** none of these refusals is logged.
  - The client log `~/mvclient/logs/2026-12-02.log` has no line for the `is a server command` errors.
  - The server log has no gate line for the refused verbs. The gate only writes `DEBUG gate call <verb>` lines for accepted verbs.
  - Only the caller sees the refusal.

**As the producer account on elever** (`sudo -u magvault-producer -i`; the documented admin-only check):

```
$ magvault encoder pause
error: refused by serve: Encoder actions are for the admin (the account serve runs as); the producer has the Project manager only   [rc=1]
$ magvault encoder priority 16fd697e 3      → same refusal
$ magvault encoder new <mag> --profile default-320p → same refusal
```

Server log:

```
2026-12-02T22:47:12Z  WARN   encoder   encoder-pause by magvault-producer refused: Encoder actions are for the admin
2026-12-02T22:47:14Z  WARN   encoder   job-priority by magvault-producer refused: Encoder actions are for the admin
2026-12-02T22:47:16Z  WARN   encoder   job-new by magvault-producer refused: Encoder actions are for the admin
```

- **Log text:** the log keeps only the first clause of the refusal; the user sees the full sentence.
- **`encoder status` is allowed for the producer** (read-only), but its backend line is wrong (see step 2).
- **Producer TUI:**
  - The dashboard reads `magvault-producer · producer (read-only)` and offers only `m Project manager` (no `t`).
  - Pressing `t` shows a popup: `The Encoder is for the admin (magvault); this account has the Project manager only.`
  - The popup is titled **"Project manager"**, not "Encoder". This is cosmetic.

## State after the test

- **Config:** `magvault.conf` matches the pre-test backup.
- **serve:** active, `encoder  GPU · default-320p-gpu · /dev/dri/renderD128`, queue **running** (not paused).
- **Kept:**
  - magvault in group `render`.
  - Packages `vainfo`, `radeontop`, `libva-wayland2` and `libxcb-dri2-0`.
  - `encoders/default-320p-gpu.enc`.
- **Test data:**
  - Test-project proxies were re-encoded.
  - `custom_encode/` holds 2 test outputs plus the empty folders of the cancelled job.
  - Encoder jobs from this test are in the DB.
- **Backups:** `/home/magvault/backup-20261203-pre5d6f535/` and `wildraid/magvault/db@pre-5d6f535`.
- **Scratch:** `/wildraid/mvtest-20261202/s4*`, `repo8`, `/home/magvault-producer/{tui_pty-s4.py,s4p*}`.
- **Not touched:** zmag, the OS disks, the recovery partition and real cards. No media went through the test box.
