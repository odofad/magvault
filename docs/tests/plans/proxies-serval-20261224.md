# Test plan: the new proxies on the test server's card, and the fixes of the sshd test

Every encode changed on 24 December 2026 (PLAN.md D53, D54, D58): a keyframe every second,
closed groups, a constant frame rate, square pixels, colour tags, the timecode, and one mono
stream for each audio channel. The CPU's line is checked by `tests/proxies.rs`. **The card's
line has never run.** This test runs it, encodes every 320p proxy on the test server again, and checks
the fixes of the sshd test (`b995a0a`).

- **Server:** The test server (`ssh <test-server>`), with its Radeon card on `/dev/dri/renderD128`. **Client:** The test client. Read `the test server's brief` on the test client first; where it and this plan differ, this plan wins.
- **Tester:** a Claude bot on the test client that runs and checks every step itself.
- **Commit under test:** the head of `main` (record it; it must include `6b1fd06`). **Before:** `61c51dd`.
- **Report:** `docs/tests/proxies-serval-<commit>-<YYYYMMDD>.md`, captures in `docs/tests/assets/<same name>/` (testing guidelines §10, §11), committed to its own branch, `claude/proxies-serval-<commit>-<YYYYMMDD>`, not to `main`.
- **Rules:** every rule in `docs/testing-guidelines.md` §9–§11. No commits to `main` while the test is open.

## What the second server makes ready

- The account `mvtestask`, as in the last test (a system account, no home, `/usr/sbin/nologin`, in no group but its own). It is there still, unless it was removed.
- The password buffer on the test client.

If one of these is missing at S00, stop and say so.

## The password

As in `docs/tests/plans/sudo-serval-20261223.md`, "The password", with no wrong password on purpose. It is `magvault`'s, in the tmux server `pw` on the test client (`tmux -L pw`), buffer `mvpw`. List buffers only with `-F '#{buffer_name} #{buffer_size}'`. If there is none, stop and ask.

## Allowed, and not

**Allowed on the test server:**
- Magvault's own actions; stopping, starting and restarting serve; `kill -9` of serve in S04.4 only.
- What the steps name below `/srv/magvault`, on test mags only.
- zmag-02 through Magvault: copy, eject, import.
- `ffprobe` and `ffmpeg` that read a mag or a proxy and write below the tester's scratch folder.
- As `mvtestask`: requests, and `chmod` of its own inbox folder (S05.3).

**No `zpool` command at all, not even one that only reads.** No `zfs` command that writes. No change to the database by hand.

**Not touched:** `/etc/ssh/`, `ssh.service` and `~magvaultclient/.ssh/authorized_keys` (the block for `magvaultreader` stays as it is); the rest of the host OS (packages, the driver, network, firewall, `/etc/sudoers.d/`, `/etc/multipath.conf`, other services and accounts); `wildraid`, its drives and its datasets outside `wildraid/magvault`; every real drive but zmag-02's, and those only through Magvault; the snapshots `golden`, `before-destructive` and `db@pre-…`; `/home/magvault/backup-*`; the alpha server, test machine A and the production hosts. Nothing is installed but the two binaries.

## Stop at once if

- a mag is lost or changed. **An encode never writes into `mags/`;**
- a proxy that was there is gone, or is not whole, while its new one is being made;
- the card or its driver hangs (`dmesg` says `amdgpu … reset` or `ring … timeout`);
- anything under "Not touched" changed.

Record the state and report. Do not repair by hand. Any other FAIL is recorded and the run goes on.

## Steps

### S00 Backup and start state
1. Back up the binaries, the config folder (with `encoders/`), `/etc/magvault` and the database (`sqlite3 .backup`) into `/home/magvault/backup-<date>-pre<commit>/`.
2. Record: the build, `magvault mags`, `zmags`, `readers`, `encoder status --all`, `status --check`; every file below `mags/` and `proxies/` with size, mtime, owner and mode; the sha256 of ten proxies; `ffmpeg -version` and `vainfo` on the test server; the free space.
3. Copy one proxy of each camera to the scratch folder: the **old** ones, for S02 and S03.

### S01 Build and install
1. Build; install `magvault` and `magvault-helper` on the test server, `magvault` on the test client, the same build, owned by root and 0755. Restart serve. Record the sha256s. No new WARN or ERROR; the health file is `ok` after two minutes.
2. **The profiles:** The test server keeps its own files. In the Profile Editor set `audio_bitrate` to `48k` in `default-320p` and `default-320p-gpu`. The audio channels row stays locked. `magvault encoder status` still says GPU.
3. `debug: on` in Settings, so that each ffmpeg line is in the log.

### S02 The card's line, camera by camera
Take one mag of each camera on the server (FS5, FS7, FX6, A7III, VG20). Re-queue its 320p job.
1. The ffmpeg lines in the log: `scale_vaapi=…,setsar=1,setparams=…`, `-fps_mode cfr -r <rate>`, `-g <rate>`, `-idr_interval 0`, the colour tags, and one `pan` for each channel of a stream with more than one. **The job ends on the GPU:** no clip on the CPU profile. Which clips are decoded on the CPU, and why, is as it was on 13 December (4:2:2 only).
2. **The checker:** `tests/proxy-check.py --source <the camera's file> <the proxy>` for every clip of the five mags. Every rule is `ok`. Give each `FAIL` with its line. (A source with an odd timecode may fail S3: say what the source has.)
3. The same frame count as the source, by `ffprobe -count_packets` on both, for every clip. **No WARN about gaps** for a camera's own clip; if there is one, give both counts and look at the source's frame times around the gap.
4. **The picture:** frame 0, the middle and the last frame of the source, the old proxy and the new one, side by side, as PNG. The same picture, shape and colour. No green, no shift, no dark or washed-out look.
5. **The sound:** for one FX6 or FS7 clip, the loudness of each source channel (`ffmpeg … volumedetect`, channel by channel) against stream 1, 2, 3 … of the proxy. The same order, silent ones silent.
6. Speed and size: the time of each job and the size of its proxies, before and after. The card's video engines are busy (testing guidelines §10).

### S03 Clips no camera here makes
Make them on the test client with ffmpeg (each 5 s, moving picture, a tone), put them on one card folder, ingest it as a client into a test project.
1. The clips: 1440x1080 with `setsar=4/3`; 1440x1080 interlaced with `setsar=4/3`; white and black bars in **full range** (`yuvj420p`, `-color_range pc`), 8-bit 4:2:0; the same in 10-bit HEVC; HLG (`bt2020nc`, `bt2020`, `arib-std-b67`) in 10-bit HEVC; one with 5 frames taken out of the middle; one with `-display_rotation 90`; one at an uneven rate, as a phone writes; one with 13 channels of sound; one with no sound; 59.94 with a drop-frame timecode.
2. The checker with `--source` on each proxy. The uneven one may fail nothing but S3.
3. **Full range:** the white of the two proxies is 235 and the black 16, within 2 (`ffmpeg -frames:v 1 -f rawvideo -pix_fmt yuv420p`), and the tag is `tv`. **This is the step most likely to fail on the card.** Say which of the two failed, and what the card gave.
4. The one with 5 frames missing: 5 repeated, one WARN with both counts, and the tone and the picture in step at the end.
5. The turned one: upright, 180x320, decoded on the CPU, encoded on the card. The next clips are decoded on the card again.
6. An HQ job (`n`, `hevc-hq`) of the 1440x1080 clip: 1920x1080, square pixels, `--type hq` all `ok`.

### S04 Every proxy again (D53)
1. `U` on the Encoder screen: the question names the jobs, the clips and the mags that are not on the server. Compare with `magvault mags` and `encoder status --all`. `n`: nothing is queued. `magvault encoder requeue --all-320p` without a terminal and without `--yes`: refused, nothing done.
2. `U`, `y`. While they run: the library and the catalogue still say that the proxies are there, and an old proxy can be copied and played until its new one is in place.
3. Ingest a small card meanwhile: its job runs next, before the rest.
4. `kill -9` serve in the middle of a clip. After the restart the jobs go on, no `.partial` file is left behind at the end, and no proxy is missing or broken.
5. At the end: no failed job. The checker on **every** proxy on the test server, without `--source`: the number of files and of `FAIL` lines, by rule. A mag that is cold keeps its old proxies, sha256 as in S00.
6. How long it took, for how many clips and hours of footage. `proxies/` before and after. How much the snapshots hold now (the Dashboard, `f`).

### S05 The fixes of the sshd test
1. **Every zmag by name:** a mag with copies on two zmags is not needed again. With one on zmag-02, evicted, cleared, and zmag-02 ejected: the log line `cold pull of …: dock zmag-02`; `exports show` of an export with that mag says `waits` and `waits for zmag-02`. No WARN `zmags not read` right after the eject. Import: `.magvault/` is 0700 if the mag has one.
2. A long export name (40 characters): `u` at 120x36 and 150x42, `magvault exports`: a gap before the next column, the time is whole. The Dashboard's cold-pull rows are clear of the border.
3. `mvtestask` with read access and the right to ask (Settings, `a`; F1 there says `any one of them`): `chmod 0750` of its inbox. One WARN in the log, the popup says `press s to mend it`. `s`, the password: one INFO that serve can read its requests again.
4. It sends 60 requests at once for a mag that is not there: 20 WARN lines, the one that says more are not logged, and a minute later one that says how many: 40.
5. `u` after the last request is gone: the line "the request stays; nothing was sent" is gone too.
6. `docs/sop/reader-keys.md` and `docs/sop/read-access.md`: read them against the last test's findings 1 to 6.

### S06 Screens
At 120x36 and 150x42: the Encoder screen (the key line fits, with `U`), its F1, the question of `U`, the running queue, the Profile Editor on `default-320p`.

### S07 End state
1. `debug` as it was. The test project, its mags and the export stay, or say what is left.
2. `readers remove` for `mvtestask`. zmag-02 is ONLINE, every mag online that was at S00, the health file is `ok`.
3. As in S00.2: every mag is there, `reconcile --all --verify-hashes` is clean, nothing below `mags/` changed but what the steps made.
4. Delete the scratch folder and the password buffer.
5. The report (§10): status line, rules kept, a PASS / FAIL / SKIPPED table per step, evidence, the screen review (§11), numbered findings with a suggested fix, sha256s, the backup location. Search the report and every capture for the password and for secrets, and say so. No names of people. **No media in the repository:** the side-by-side frames of S02.4 are of test cards only, as small PNGs (at most 640 wide); leave out any that shows a person.
