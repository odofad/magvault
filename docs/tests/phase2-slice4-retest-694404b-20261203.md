# Phase 2 Slice 4 (Encoder): retest of the fixes at commit 694404b

- **Date:** 2026-12-03, 09:08–09:30 SAST (07:08–07:30 UTC; log times below are UTC).
- **Server:** elever (Radeon PRO WX 2100, VAAPI on `/dev/dri/renderD128`). **Client:** rafiki, with the producer key.
- **No code was changed.** `/home/magvault/magvault` was fast-forwarded as `magvault` from 629c5a2 to **694404b** ("Slice 4 fixes from the encoder hardware test (5d6f535)").

## Summary

| Item | Result |
|---|---|
| 1. TUI: `+` twice raises the same job across a re-sort; the cursor follows the job | **PASS** |
| 2a. Client `magvault encoder …` on rafiki → WARN in the client log | **PASS** |
| 2b. SSH gate (producer key) → refusal with its reason in the server log | **PASS** |
| 2c. Producer `t` → popup titled "Encoder"; serve logs the whole reason | **PASS** |
| 3. Ad-hoc picker has no temp-project mags; CLI refuses them | **PASS** |
| 4. `encoder status` shows serve's live backend and a restart note; CPU fallback; restore; producer status | **PASS** |
| 5. Cancelling a running job removes its empty output folders | **PASS** |
| 6. Regression: a normal GPU encode | **PASS** |
| `cargo test` and the Phase 1 e2e as root | **PASS**: 104 unit tests; `ALL PHASE 1 E2E CHECKS PASSED`, **134 ok** (the doc's 135 minus one with a usable GPU), 11m33s |

## Prep

- **Backup:** `/home/magvault/backup-20261203-pre694404b/` holds:
  - the 5d6f535 binaries;
  - `config/` with `magvault.conf` and `path.conf`;
  - `etc-magvault/` and `encoders/`;
  - the sqlite DB;
  - `id magvault` from before the test.
- **Snapshot:** `wildraid/magvault/db@pre-694404b`.
- **Build:**
  - `cargo build --release` as magvault on elever finished in 21.5 s. The one known warning remains (`field name is never read`).
  - The diff from 5d6f535 touches `src/encoder.rs`, `gate.rs`, `help.rs`, `main.rs`, `projects.rs`, `serve.rs`, `tui/server.rs`, `docs/phase2.md` and `tests/e2e-phase1.sh`.
- **Installed:** `/usr/local/bin/magvault` sha256 **`bd156a3abff2ce01cf5ba347f47e65fa33f35b07991917cb0b8c2c89a0ae0235`**. `magvault-helper` is unchanged, `84ddbcf35abd21486260078f174e4496740a85cf0825f3ca4c9046f21e6b4ae6`.
- **rafiki:** rafiki has no git or cargo, so **no pull or build was done there**. Instead the elever build was copied host to host:
  - The old pair (`39d22169…` / `84ddbcf3…`) is saved in `~/mvclient-bin/old-20261203-pre694404b/`.
  - A client TUI was running on rafiki (PID 7624, started 08:55 SAST), which made a direct overwrite fail (`scp: dest open "mvclient-bin/magvault": Failure`). The binary was therefore copied to a temporary name and renamed over the old one. The running TUI keeps the old binary until it is restarted.
  - The sha256 sums match on both hosts.
- **serve restart:** at 07:09:51Z, logged `INFO encoder encoder: GPU (default-320p-gpu on /dev/dri/renderD128)`.

## 1. TUI cursor follows the job: PASS

Setup on the CLI:

- `encoder pause`, `requeue 1986c906`, `requeue 44b46320`, then `priority … 0` for both.
- Both jobs were waiting at `prio +0`: 44b46320 (S2TuiReal) on row 1 and 1986c906 (S2RetestApproved) on row 2.

In `t` (pty bot, as magvault): ↓ to row 2 (Selected job `320p job 1986c906`), then `+` twice.

```
after 1st +:  ║ ▶ 320p   20261127_e5c2fb31-…  S2RetestApproved  default-320p  · prio +1 …   Selected: 320p job 1986c906, Priority +1
              ║   320p   20261127_ab6b0673-…  S2TuiReal  default-320p  · prio +0 …
after 2nd +:  ║ ▶ 320p   20261127_e5c2fb31-…  S2RetestApproved  default-320p  · prio +2 …   Selected: 320p job 1986c906, Priority +2
              ║   320p   20261127_ab6b0673-…  S2TuiReal  default-320p  · prio +0 …
```

```
2026-12-03T07:11:04Z  INFO   encoder   job-priority by magvault: 320p job 1986c906 for 20261127_e5c2fb31-…: priority 1
2026-12-03T07:11:06Z  INFO   encoder   job-priority by magvault: 320p job 1986c906 for 20261127_e5c2fb31-…: priority 2
```

- **CLI** `encoder status`: `1986c906 … waiting prio +2` and `44b46320 … waiting prio +0`.
- **DB** `encoder_jobs`: `1986c906 queued 2`, `44b46320 queued 0`.

## 2. Producer refusals are logged: PASS

**a. Client config on rafiki.** Commands `~/magvault.sh encoder pause` and `~/magvault.sh encoder priority 44b46320 3`. On stderr (unchanged), with rc 1:

```
error: `encoder` is a server command; this config directory is a client (`mode: client`)
```

Client log `~/mvclient/logs/2026-12-03.log`:

```
2026-12-03T07:11:20Z  WARN   encoder   encoder pause refused: the Encoder is on the server, for the admin; client keys (producer or not) cannot use it (this config directory is a client)
2026-12-03T07:11:22Z  WARN   encoder   encoder priority 44b46320 3 refused: the Encoder is on the server, for the admin; client keys (producer or not) cannot use it (this config directory is a client)
```

**b. SSH gate with the producer key.** Commands `ssh -i ~/.ssh/magvault_dit-rafiki magvaultclient@elever "encoder pause"` and `"… magvault encoder resume"`. Both returned rc 1:

```
error: command refused by the Magvault gate: the Encoder is on the server, for the admin; client keys (producer or not) cannot use it
```

Server log:

```
2026-12-03T07:11:24Z  WARN   client    rafiki  Encoder by client producer key rafiki refused: the Encoder is on the server, for the admin; client keys (producer or not) cannot use it (command: encoder pause)
2026-12-03T07:11:24Z  WARN   client    rafiki  Encoder by client producer key rafiki refused: the Encoder is on the server, for the admin; client keys (producer or not) cannot use it (command: encoder resume)
```

The queue was unchanged. The second line records `magvault encoder resume` as `encoder resume`.

**c. Producer `t` in the server TUI** (as magvault-producer on elever):

- The dashboard offers only `m Project manager`.
- `t` opens a popup **titled "Encoder"**: `The Encoder is for the admin (magvault); this account has the Project manager only.`
- The status line reads `refused: Encoder actions are for the admin (the account serve runs as); the producer has the Project manager only`.

```
2026-12-03T07:11:54Z  WARN   encoder   encoder-open by magvault-producer refused: Encoder actions are for the admin (the account serve runs as); the producer has the Project manager only
2026-12-03T07:12:02Z  WARN   encoder   encoder-pause by magvault-producer refused: Encoder actions are for the admin (the account serve runs as); the producer has the Project manager only
```

The reason is now logged in full (in 5d6f535 it was cut after "for the admin").

## 3. No temp-project mags in the ad-hoc picker: PASS

- RetestTemp (kind `temp`, open) has one mag, `20261127_dc775fce-…`, with 1 clip, so a qualifying temp mag exists.
- The `n` picker lists the 7 real-project mags: S2CliApproved2, S2RetestApproved, RealTest ×2, S2TuiReal, S2CliRenamed and S2TuiApproved. **RetestTemp is not listed** (in 5d6f535 it was).
- On the CLI:

```
$ magvault encoder new 20261127_dc775fce-1c74-411c-b7d6-3c50eee76563 --profile default-320p
error: refused by serve: mag 20261127_dc775fce-… is in the temp project RetestTemp; ad-hoc jobs are for mags of real projects (merge or approve the temp first)   [rc=1]
2026-12-03T07:12:28Z  WARN   encoder   job-new by magvault refused: mag 20261127_dc775fce-… is in the temp project RetestTemp; ad-hoc jobs are for mags of real projects (merge or approve the temp first)
```

## 4. `encoder status` shows the running serve's backend: PASS

**Config changed without a restart** (`vaapi_device: /dev/dri/none` appended). Output for both magvault and magvault-producer:

```
encoder  GPU · default-320p-gpu · /dev/dri/renderD128
         magvault.conf changed since serve started (encoder: gpu · CPU default-320p · GPU default-320p-gpu · /dev/dri/none); restart serve to use it
```

After `resume`, both queued jobs really ran on the GPU, which matches status:

```
2026-12-03T07:12:47Z  INFO   encoder   320p job 1986c906 … started: 1 clip(s), GPU profile default-320p-gpu
2026-12-03T07:12:50Z  INFO   encoder   320p job 1986c906 … done: 1 clip(s) on the GPU (default-320p-gpu) in 2 s
2026-12-03T07:12:53Z  INFO   encoder   320p job 44b46320 … done: 1 clip(s) on the GPU (default-320p-gpu) in 2 s
```

**Restart with the bad device: the CPU fallback regression.** Status (magvault and producer alike):

```
encoder  CPU · default-320p (GPU not usable: /dev/dri/none: No such file or directory (os error 2) (is magvault in group render? check with vainfo))
```

Log:

```
2026-12-03T07:13:08Z  INFO   encoder   encoder: CPU (default-320p; GPU not usable, see the next line)
2026-12-03T07:13:12Z  INFO   encoder   job-requeue by magvault: 320p job 44b46320 … re-queued (every clip is encoded again)
2026-12-03T07:13:13Z  WARN   encoder   GPU not used, 320p jobs run on the CPU profile default-320p: /dev/dri/none: No such file or directory (os error 2) (is magvault in group render? check with vainfo)
2026-12-03T07:13:15Z  INFO   encoder   320p job 44b46320 … done: 1 clip(s) on the CPU (default-320p) in 2 s
```

- **ffprobe** `proxies/db/20261127_ab6b0673-…/PRIVATE/M4ROOT/CLIP/C0001.MP4.mp4`: h264 568x320 yuvj420p, 50/1, 192 frames; aac 2 ch. No temp file was left.

**Restore:**

- `magvault.conf` was copied back. `cmp` against the pre-test backup is identical, mode and owner are unchanged (`-rw-r--r-- magvault:magvault-producer`), and `producer_keys: rafiki` is the last line.
- Before the restart, status correctly kept the running state and added the note:

```
encoder  CPU · default-320p (GPU not usable: /dev/dri/none: …)
         magvault.conf changed since serve started (… · /dev/dri/renderD128); restart serve to use it
```

- After the restart (07:13:34Z): `INFO encoder encoder: GPU (default-320p-gpu on /dev/dri/renderD128)`.
- Status shows `encoder  GPU · default-320p-gpu · /dev/dri/renderD128` for both magvault and magvault-producer.

**Producer status:** no longer `CPU … Permission denied`. It shows exactly what serve uses, including the restart note.

## 5. Cancelling a running job removes its empty folders: PASS

- **Setup:** `encoder new 20261127_ba5b8373-… --profile hevc-hq` (RealTest, 3 clips) created custom job c3c59897, which started on the `CPU profile hevc-hq`.
- **While it ran:** `custom_encode/20261127_ba5b8373-…/hevc-hq/PRIVATE/AVCHD/BDMV/STREAM/.00000.MTS.mp4.partial` (1.8 MB).
- **`encoder cancel c3c59897`:**

```
2026-12-03T07:14:39Z  INFO   encoder   job-cancel by magvault: custom job c3c59897 …: cancel requested (the running clip stops)
2026-12-03T07:14:40Z  INFO   encoder   custom job c3c59897 … cancelled (0 of 3 clip(s) done)
```

- **After the cancel:**
  - No ffmpeg was running.
  - `ls -d custom_encode/20261127_ba5b8373*` → `No such file or directory`: the whole tree was removed up to `custom_encode/`.
  - The folders of the two finished ad-hoc outputs were kept.

**Leftover from the 5d6f535 test:** `custom_encode/20150101_05aaef20-…/hevc-hq/PRIVATE/AVCHD/BDMV/STREAM/` (empty) was still there. Nothing removes old folders on its own: serve doesn't clean on start, and the first cancel only cleaned its own job's folders.

- Then I ran and cancelled a job for the same clip: custom job 9c6c5ef9, `--profile hevc-hq --file PRIVATE/AVCHD/BDMV/STREAM/00000.MTS`, cancelled 07:15:04Z, `0 of 1 clip(s) done`.
- serve's own cleanup removed that empty tree, up to and including `custom_encode/20150101_05aaef20-…/`.
- Nothing was removed by hand.

## 6. Regression: a normal GPU encode: PASS

- **Job:** `requeue 16fd697e` (S2CliRenamed, 4 clips: AVCHD plus 3 XDCAM MXF) logged `started: 4 clip(s), GPU profile default-320p-gpu` and then `done: 4 clip(s) on the GPU (default-320p-gpu) in 14 s` (07:13:54Z).
- **No WARN** after the restart (count 0).
- **ffmpeg command line** (from `ps`, job 0d945cb4, 07:14:19Z):

  ```
  -vaapi_device /dev/dri/renderD128 -i …/C0001.MP4 -map 0:v:0 -map 0:a? -map_metadata 0 -fps_mode passthrough -vf format=nv12,hwupload,scale_vaapi=w=568:h=320 -c:v h264_vaapi -rc_mode CQP -qp 26 -c:a aac -b:a 128k -movflags +faststart -f mp4
  ```

- **GPU busy:** `card1/device/gpu_busy_percent` reached 100 at 07:13:44Z, 92 at 07:13:48 and 81 at 07:13:53Z; it was 0 when idle.
- **ffprobe:** all h264 568x320 with exact fps.
  - `00000.MTS.mp4`: 25/1, 130 frames, aac 2 ch.
  - `Clip0001.MXF.mp4`: 25/1, 144 frames.
  - `Clip0002.MXF.mp4`: 50/1, 240 frames.
  - `Clip0003.MXF.mp4`: 50/1, 336 frames.
  - The MXF clips keep 4 mono aac tracks each, plus the timecode data stream.
- **Phase 1 e2e as root** (fresh clone at 694404b): GPU branch, **134 ok, 0 FAIL**. Every new Encoder check passed, including:
  - `+ + raises the same job across the re-sort`;
  - `client keys: encoder refused on the client and by the gate, each refusal logged`;
  - `no ad-hoc job on a temp-project mag`;
  - `encoder status: serve's live backend …`;
  - `… temp file and empty folders removed`.
  - Loop devices were the same before and after, and nothing was left mounted under `/media`.
- **`cargo test`:** 104 passed.

## Notes (not failures)

- On rafiki, the client's stderr still says ``error: `encoder` is a server command; …``. The new, fuller reason is only in the client log.
- At serve start on the CPU, the WARN still comes about 5 s after the `see the next line` INFO, with another line in between. The order is the same as in 5d6f535 and was not on the fix list.
- These items were left unchanged on purpose, as `docs/phase2.md` says:
  - the ad-hoc confirm button can be pushed out of view;
  - finished rows name the job's profile;
  - the ffmpeg exit text for a bad device is hard to read.

## State after the test

- **serve:** active on 694404b, `encoder  GPU · default-320p-gpu · /dev/dri/renderD128`, queue **running** (not paused).
- **Config:** `magvault.conf` is byte-identical to the pre-test backup. magvault stays in group `render`.
- **Test data:**
  - Test-project proxies were re-encoded: S2RetestApproved, S2TuiReal (last on the CPU in step 4, a valid proxy), S2CliRenamed and RealTest ad404700.
  - New DB rows for jobs c3c59897 and 9c6c5ef9 (cancelled).
  - `custom_encode/` holds the two finished ad-hoc outputs from the last test. No empty leftovers remain.
- **Scratch:**
  - On wildraid: `/wildraid/mvtest-20261202/s4r*`, `s4r-*` and `repo9`.
  - In magvault-producer's home: `/home/magvault-producer/s4r*`.
- **Not touched:** zmag, the OS disks, the recovery partition and real cards. No media went through the test box.
