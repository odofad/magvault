# Serval close-out at 9b5eca9: the 5a74744 fixes, the producer refusal, a mirror zmag

**Status: FAIL (blocking FAIL at C04).** 4 PASS, 1 FAIL, 12 NOT RUN. Every verdict below comes from runner checks, not from the model.

- **Server:** serval (192.168.103.251), pool wildraid (mirror of YGJ84SWA and YGK4DNBA). **Client:** serihopper (192.168.103.248), driven by a person, not by the runner.
- **Commit under test:** 9b5eca9 (main). **Baseline:** docs/tests/serval-gpu-events-5a74744-20261213.md.
- **Times:** log lines and event files carry UTC (Z).
- **Run:** finished 2026-12-16T00:06:27+00:00, 3 min 29 s of work, 8 min waiting for people
- **Plan:** magvault_closeout_9b5eca9 (mode read_only)
- **Model:** qwen4-35b-a3b-ud-q4_k_xl, commentary only (0 turns). Transcript: magvault_closeout_9b5eca9_20261215_235442.jsonl
- **Captures:** magvault_closeout_9b5eca9_20261215_235442/captures/ (0 files, index.md beside them)

## Rules kept

- Out of bounds, not touched: wildraid's drives, the OS SSD (apart from /home/serval/ test files), sshd, WireGuard, elever, production hosts.
- No zpool import by hand in any form; the only import is the Zmag manager's i in C14. Auto-backup stayed off.
- The spares ZC20L911 and 314AKTRKFWCC were written only in C14, after Wium's yes in this session.
- Privileged and client steps were done by a person at a human stop; the runner checked their results read-only.
- Every command and key went through the allowlist on goofy and again on serval: 0 commands, 50 check commands, 0 scripted TUI actions, 0 model TUI calls; 0 refused.
- No `zpool import`, `zfs destroy`, sshd, authorized_keys or /dev/sdX in any command or typed text (refused in every mode, on both ends).
- No stored secret was used in this run.
- tmux: only this run's own llm_ sessions on the llm_runner socket; all closed at the end.
- Human stop at C00 (manual step): **done** after 90 s.
- Human stop at C01 (manual step): **done** after 270 s.
- Human stop at C03 (manual step): **done** after 75 s.
- Human stop at C04 (manual step): **done** after 60 s.

## Slips

None recorded by the runner.

## Results

| Step | Result | Verdict from | Model said | Checks | Human stop |
|---|---|---|---|---|---|
| C00 Backup and snapshot | PASS | runner checks | - | 2/2 | done |
| C01 Build, install, restart serve; serihopper binary; start state | PASS | runner checks | - | 6/6 | done |
| C02 Start state (read-only) | PASS | runner checks | - | 8/8 | - |
| C03 F1 requeue the FX6 job, first time | PASS | runner checks | - | 4/4 | done |
| C04 F1 requeue the FX6 job again | FAIL | runner checks | - | 5/6 | done |
| C05 F2 requeue the FS5 job; the proxy | NOT RUN | runner | - | - | - |
| C06 F2 ingest FS5 again from serihopper | NOT RUN | runner | - | - | - |
| C07 Screens as llmtest; F2 25i in Logging, F6 Library at 120x36 | NOT RUN | runner | - | - | - |
| C08 F4 Logging reopen asks; F7 status message (admin TUI) | NOT RUN | runner | - | - | - |
| C09 F5 Encoder during a job (admin TUI) | NOT RUN | runner | - | - | - |
| C10 F8 one log line per new event file | NOT RUN | runner | - | - | - |
| C11 F9 ffprobe line on serihopper | NOT RUN | runner | - | - | - |
| C12 Set up magvault-producer | NOT RUN | runner | - | - | - |
| C13 Producer refusals | NOT RUN | runner | - | - | - |
| C14 Mirror zmag on ZC20L911 and 314AKTRKFWCC (only after Wium's yes) | NOT RUN | runner | - | - | - |
| C15 Scrub, CRC, dmesg | NOT RUN | runner | - | - | - |
| C16 End state | NOT RUN | runner | - | - | - |

### C00 Backup and snapshot: PASS

- PASS **snap** `[snap] run: zfs list -t snapshot -o name -r wildraid/magvault/db -> contains="wildraid/magvault/db@pre-9b5eca9"`: snapshot db@pre-9b5eca9
  - value: `NAME | wildraid/magvault/db@pre-7e19732 | wildraid/magvault/db@pre-78837b2 | wildraid/magvault/db@pre-5a74744 | wildraid/magvault/db@pre-9b5eca9`
- PASS **old_bin** `[old_bin] run: sha256sum /usr/local/bin/magvault -> sha256="ffb71dbb"`: still the 5a74744 build before the install
  - value: `ffb71dbb0f14292777352a281ea669b1e832a80d772e9c228b13d679c3c80f48`

### C01 Build, install, restart serve; serihopper binary; start state: PASS

- PASS **active** `[active] run: systemctl is-active magvault-serve -> regex="^active$"`
  - value: `active`
- PASS **new_bin** `[new_bin] run: sha256sum /usr/local/bin/magvault -> regex="^[0-9a-f]{64} ", not_regex="^ffb71dbb"`: /usr/local/bin/magvault at 9b5eca9
  - value: `4f2ff7b0a99e9425d84846ef2a981c6a6e8a536f73c77bb1f0f0f5ac70e12518  /usr/local/bin/magvault`
- PASS **helper** `[helper] run: sha256sum /usr/lib/magvault/magvault-helper -> regex="^[0-9a-f]{64} "`: /usr/lib/magvault/magvault-helper at 9b5eca9
  - value: `aaba7f2ab22fe3ca466cc12e3f69518287ed044f280cfb53c595140a302be63c  /usr/lib/magvault/magvault-helper`
- PASS **version** `[version] run: magvault --version -> exit_code=0, regex="^magvault "`
  - value: `magvault 0.1.0`
- PASS **since** `[since] run: systemctl show magvault-serve -p ActiveState,ActiveEnterTimestamp -> contains="ActiveState=active"`
  - value: `ActiveState=active | ActiveEnterTimestamp=Wed 2026-12-16 00:00:10 UTC`
- PASS **spares** `[spares] run: lsblk -d -o NAME,SERIAL,WWN,SIZE,TYPE -> contains=["ZC20L911", "314AKTRKFWCC"]`: start state of the two spares (serial, WWN, size), verbatim in the evidence
  - value: `NAME  SERIAL               WWN                 SIZE TYPE | loop0                                         66.8M loop | loop1                                          1.5M loop | loop2                   ...`

### C02 Start state (read-only): PASS

- PASS **integrity** `[integrity] db_query: PRAGMA integrity_check -> expect_rows=[["ok"]]`
  - value: `[{"integrity_check": "ok"}]`
- PASS **schema** `[schema] db_query: SELECT value FROM meta WHERE key='schema_version' -> expect_rows=[["5"]]`: CONFIRM if 9b5eca9 changed the schema
  - value: `[{"value": "5"}]`
- PASS **outbox** `[outbox] db_query: SELECT COUNT(*) AS n FROM event_outbox -> expect_rows=[[0]]`
  - value: `[{"n": 0}]`
- PASS **mags** `[mags] db_query: SELECT COUNT(*) AS n FROM mags m JOIN projects p ON p.id=m.project_id WHERE p.name='ServalTest' AND m.status='online' -> expect_rows=[[4]]`
  - value: `[{"n": 4}]`
- PASS **clips_ready** `[clips_ready] db_query: SELECT COUNT(*) AS n FROM clips c JOIN mags m ON m.id=c.mag_id JOIN projects p ON p.id=m.project_id WHERE p.name='ServalTest' AND c.proxy_status='ready' -> expect_rows=[[11]]`
  - value: `[{"n": 11}]`
- PASS **events** `[events] run: ls /srv/magvault/events -> count={"regex": "-\\d{8}-", "op": ">=", "value": 7}`
  - value: `7`
- PASS **pool** `[pool] run: zpool status wildraid -> regex=["state: ONLINE", "errors: No known data errors"]`
  - value: `pool: wildraid | state: ONLINE | scan: scrub repaired 0B in 00:00:07 with 0 errors on Sun Dec 13 16:42:30 2026 | config: | NAME                        STATE     READ WRITE CKSUM | wildraid             ...`
- PASS **no_zmag_yet** `[no_zmag_yet] run: zpool list -H -> not_regex="^zmag-"`: no zmag pool before C14
  - value: `wildraid	1.81T	796M	1.81T	-	-	0%	0%	1.00x	ONLINE	-`

### C03 F1 requeue the FX6 job, first time: PASS

- PASS **done** `[done] run: grep -c 'eb1f8667.*done: ' /srv/magvault/logs/2026-12-16.log -> number={"op": ">=", "value": 1}`: waits for the job's done line (CONFIRM the wording)
  - value: `1`
- PASS **info_once** `[info_once] run: grep -c 'the GPU cannot decode h264 High 4:2:2 Intra' /srv/magvault/logs/2026-12-16.log -> number={"op": "==", "value": 1}`: F1: exactly one INFO line (encoder/worker.rs)
  - value: `1`
- PASS **no_warn** `[no_warn] run: grep -c 'failed with GPU decoding' /srv/magvault/logs/2026-12-16.log -> number={"op": "==", "value": 0}`: F1: the old WARN is gone
  - value: `0`
- PASS **no_error** `[no_error] run: grep -c ERROR /srv/magvault/logs/2026-12-16.log -> number={"op": "==", "value": 0}`
  - value: `0`

### C04 F1 requeue the FX6 job again: FAIL

- PASS **args** `[args] run: ps -C ffmpeg -ww -o args -> contains=["PDTV-FX6_3985", "-vaapi_device", "hwupload"], not_contains="-hwaccel"`: F1: the first ffmpeg seen for 3985 decodes on the CPU (no -hwaccel try)
  - value: `COMMAND | /usr/bin/ffmpeg -hide_banner -nostdin -y -loglevel error -vaapi_device /dev/dri/renderD128 -i /srv/magvault/mags/20261127_f695903c-12dc-4b78-bdad-6d8043aa8891/XDROOT/Clip/PDTV-FX6_3985.MXF - ...`
- PASS **done_twice** `[done_twice] run: grep -c 'eb1f8667.*done: ' /srv/magvault/logs/2026-12-16.log -> number={"op": ">=", "value": 2}`: waits for the second done line (CONFIRM the wording)
  - value: `2`
- PASS **still_once** `[still_once] run: grep -c 'the GPU cannot decode h264 High 4:2:2 Intra' /srv/magvault/logs/2026-12-16.log -> number={"op": "==", "value": 1}`: F1: no new line on the second requeue
  - value: `1`
- PASS **first_s** `[first_s] run: grep 'eb1f8667.*done: ' /srv/magvault/logs/2026-12-16.log -> number={"extract": " in (\\d+) s", "op": ">", "value": 0}`: seconds of the C03 run (CONFIRM: the done line says 'in N s')
  - value: `78`
- PASS **second_s** `[second_s] run: grep 'eb1f8667.*done: ' /srv/magvault/logs/2026-12-16.log -> number={"extract": " in (\\d+) s", "which": "last", "op": ">", "value": 0}`: seconds of this run
  - value: `78`
- FAIL **faster** `[faster] compare: {'a': 'second_s', 'op': '<=', 'b': 'first_s', 'offset': -2} -> `: F1: about 4 s faster (at least 2 s; CONFIRM the margin)
  - value: `second_s=78 <= first_s=78 -2`
  - not true: second_s=78 <= first_s=78 -2

### C05 F2 requeue the FS5 job; the proxy: NOT RUN

**Notes:** stopped at the first blocking FAIL (C04)


### C06 F2 ingest FS5 again from serihopper: NOT RUN

**Notes:** stopped at the first blocking FAIL (C04)


### C07 Screens as llmtest; F2 25i in Logging, F6 Library at 120x36: NOT RUN

**Notes:** stopped at the first blocking FAIL (C04)


### C08 F4 Logging reopen asks; F7 status message (admin TUI): NOT RUN

**Notes:** stopped at the first blocking FAIL (C04)


### C09 F5 Encoder during a job (admin TUI): NOT RUN

**Notes:** stopped at the first blocking FAIL (C04)


### C10 F8 one log line per new event file: NOT RUN

**Notes:** stopped at the first blocking FAIL (C04)


### C11 F9 ffprobe line on serihopper: NOT RUN

**Notes:** stopped at the first blocking FAIL (C04)


### C12 Set up magvault-producer: NOT RUN

**Notes:** stopped at the first blocking FAIL (C04)


### C13 Producer refusals: NOT RUN

**Notes:** stopped at the first blocking FAIL (C04)


### C14 Mirror zmag on ZC20L911 and 314AKTRKFWCC (only after Wium's yes): NOT RUN

**Notes:** stopped at the first blocking FAIL (C04)


### C15 Scrub, CRC, dmesg: NOT RUN

**Notes:** stopped at the first blocking FAIL (C04)


### C16 End state: NOT RUN

**Notes:** stopped at the first blocking FAIL (C04)


## Screen review

No screens were captured.

## Findings

1. C04 check faster failed: not true: second_s=78 <= first_s=78 -2. *Fix:* (for a person to write)

## sha256s

| Step | Check | sha256 |
|---|---|---|
| C00 | old_bin still the 5a74744 build before the install | ffb71dbb0f14292777352a281ea669b1e832a80d772e9c228b13d679c3c80f48 |
| C01 | new_bin /usr/local/bin/magvault at 9b5eca9 | 4f2ff7b0a99e9425d84846ef2a981c6a6e8a536f73c77bb1f0f0f5ac70e12518  /usr/local/bin/magvault |
| C01 | helper /usr/lib/magvault/magvault-helper at 9b5eca9 | aaba7f2ab22fe3ca466cc12e3f69518287ed044f280cfb53c595140a302be63c  /usr/lib/magvault/magvault-helper |

## Backup location

/home/magvault/backup-20261215-pre9b5eca9/ and the ZFS snapshot wildraid/magvault/db@pre-9b5eca9.
- C00 snap: present (snapshot db@pre-9b5eca9)

## Secret check

no secrets were loaded in this run; 10 output files

## Summary (written by the model, commentary only)

**Summary:** The retest of serval 5a74744 at magvault 9b5eca9 progressed through the backup/snapshot, build-install-restart, and read-only start-state steps, all of which passed, and the first F1 requeue of the FX6 job also passed. The second F1 requeue of the FX6 job failed, so F1 is not confirmed as fixed and needs a human's attention before anything downstream is trusted. Every step from the F2 requeue of the FS5 job onward was not run, which leaves F2, F4, F5, F6, F7, F8 and F9 unverified, as well as the producer setup and its refusal checks, the scrub/CRC/dmesg step, and the end-state check. The mirror zmag on ZC20L911 and 314AKTRKFWCC was not run and is explicitly gated on Wium's yes, so that gate still needs a person to answer it. Per the close-out rule, the remaining verdicts must come from a person rather than from checks, so the retest cannot be closed out on the current results.

