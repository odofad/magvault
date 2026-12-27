# Test plan: a gap in a clip, filled by the fps filter, on the test server's card

A short retest. The proxy test at `aca7d76` had one FAIL (S03.4): 5 missing frames gave 10
repeated and 3 left out, and the picture ended 80 ms late. The rate is now set by the `fps`
filter, before the scale (PLAN.md D58). `tests/proxies.rs` checks the CPU's line. This test
checks the card's: the filter has not yet run on frames that stay on the card.

- **Server:** The test server (`ssh <test-server>`). **Client:** The test client. `the test server's brief` holds; where it and this plan differ, this plan wins.
- **Tester:** a Claude bot on the test client that runs and checks every step itself.
- **Commit under test:** the head of `dev2` on Forgejo (record it). **Before:** `aca7d76`.
- **Report:** `proxies-gap-serval-<commit>-<YYYYMMDD>` with its evidence, in `odofad/test-evidence` on Forgejo. A failed step becomes an issue labelled `test-failure`.
- **Rules:** `docs/testing-guidelines.md` §9–§11. No commits to `dev2` while the test is open.

## What has to be ready

- **The password buffer** on the test client: tmux server `pw`, buffer `mvpw`, as in `docs/tests/plans/proxies-serval-20261224.md`, "The password". It was deleted after the last test. If it is missing at T00, stop and ask.
- No test account and no second zmag are needed.

## Allowed, and not

As in `docs/tests/plans/proxies-serval-20261224.md`, but less:

- **Allowed on the test server:** installing the two binaries, restarting serve, `debug` in `magvault.conf`, re-queueing the 320p jobs named here, the change and its undoing in `hevc-hq` (T04.1), and reading mags and proxies with `ffprobe` and `ffmpeg` (output on the test client).
- **Not allowed:** any `zpool` command, any `zfs` command that writes, any action on a zmag, `U` (every proxy again), and everything under "Not touched" there. `/etc/ssh` stays as it is.

**Stop at once if** a mag is lost or changed, a proxy is gone or not whole while its new one is made, or the card or its driver hangs.

## Steps

### T00 Backup and start state
1. Back up as in S00.1 of the last plan, into `/home/magvault/backup-<date>-pre<commit>/`.
2. Record the build, `magvault mags`, `zmags`, `encoder status --all`, `status --check`, every file below `mags/` and `proxies/` with its size and mtime, and the sha256 of every proxy.

### T01 Build and install
1. Build; install `magvault` and `magvault-helper` on the test server and `magvault` on the test client, the same build. Restart serve. Record the sha256s. No new WARN or ERROR; the health file is `ok` after two minutes.
2. `debug: yes` in `magvault.conf`, then a restart of serve.

### T02 The made-up clips
Re-queue the 320p job of P-Proxy's Mag01 (`b75c5d75`, 11 clips).
1. **The lines in the log:** `fps=<rate>` stands before `scale_vaapi` (after `deinterlace_vaapi`, or before `scale=…,hwupload` for a clip decoded on the CPU), and `-fps_mode cfr -r <rate>` is still there. The job ends on the GPU; no clip falls back to the CPU profile.
2. **The gap clip** (`A06_5missing.mp4`): 125 frames, 5.00 s. One WARN: 5 repeated, 0 left out, the source has 120. Each proxy frame matched to its source frame (`match.py` of the last test): frame 59 repeated 5 times, no other repeat, none left out, 0 ms late at the end.
3. **The uneven clip** (`A08`, the .mov): the WARN's counts, the frame count, and the largest distance between a frame's time in the proxy and in the source: not more than one frame.
4. **The other nine:** the same frame count as at `aca7d76`, no WARN. White and black of A03 and A04 are 235 and 16, within 2.
5. `tests/proxy-check.py --source` on all 11: every rule is `ok`.

### T03 A few normal clips
Re-queue the 320p jobs of one FS5, one FX6 and one VG20 mag (the ones of S02): a clip decoded on the card, one decoded on the CPU, an interlaced one.
1. On the GPU, the decoding as before. The checker with `--source`: every rule `ok`. The same frame count as the source. No WARN.
2. The time of each job against the last test: about the same.

### T04 The small fixes
1. Profile Editor: change `audio_bitrate` in `hevc-hq` and Ctrl+S. "unsaved changes" goes, and `↓` opens the next file without a question. Put the value back the same way.
2. Enter on "audio channels": the message is whole at 150x42 and 120x36.
3. `default-320p` and `default-320p-gpu`: the check says which one is the card's and which the CPU's.
4. F1 on the Encoder screen: no line touches the border.

The inbox findings (log module `readers`, the popup's sentence after `s`) are covered by unit tests; they need a test account, so they are not in this run.

### T05 End state
1. `debug: no` again, serve restarted; `magvault.conf` and the profiles are as in the backup.
2. Every mag is there and nothing below `mags/` changed. Only the proxies of the four mags are new; no `.partial` is left. The health file is `ok`.
3. Delete the scratch folder and the password buffer.
4. The report (§10), searched for the password and for secrets. No names of people, no media files.
